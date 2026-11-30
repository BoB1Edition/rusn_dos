// Ver: 7 File: ./src/app.rs
use bus::Display;
use bus::peripherals::keyboard::Keyboard;
use dos::bat::BatConfig;
use dos::{DiskDriver, DosSystem, loader};
use emu_config::{
    DriverConfig, EnvironmentConfig, MachineConfig, Resolution, SoundConfig, VideoConfig,
};
use gui::EmuWindow;
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    ffi::OsStr,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct App {
    #[serde(default = "default_title")]
    pub title: String,
    #[serde(default)]
    pub resolution: Resolution,
    #[serde(default)]
    pub machine: MachineConfig,
    #[serde(default)]
    pub video: VideoConfig,
    #[serde(default)]
    pub sound: SoundConfig,
    #[serde(default)]
    pub drivers: Vec<DriverConfig>,
    #[serde(default)]
    pub environment: EnvironmentConfig,
}

fn default_title() -> String {
    "rust_dos".to_string()
}

impl Default for App {
    fn default() -> Self {
        Self {
            title: default_title(),
            resolution: Resolution::default(),
            machine: MachineConfig::default(),
            video: VideoConfig::default(),
            sound: SoundConfig::default(),
            drivers: vec![DriverConfig::default()],
            environment: EnvironmentConfig::default(),
        }
    }
}

impl App {
    fn make_drivers(&self) -> Vec<DiskDriver> {
        self.drivers
            .iter()
            .filter_map(|c| {
                c.letter.chars().next().map(|l| DiskDriver {
                    letter: l.to_ascii_uppercase(),
                    root_path: PathBuf::from(&c.path),
                    read_only: c.read_only,
                })
            })
            .collect()
    }

    fn is_bat(p: &Path) -> bool {
        let result = matches!(
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_uppercase())
                .as_deref(),
            Some("BAT") | Some("CMD")
        );
        result
    }

    fn initial_dos_dir(&self, program: &Path, workdir: &Path) -> (char, String) {
        let (mut drive, mut dir) = self
            .determine_program_drive_and_dir(program)
            .unwrap_or(('C', String::new()));
        let (wd, wdir, explicit) = self.parse_workdir(workdir);
        if explicit || (!wdir.is_empty() && wdir != ".") {
            drive = wd;
            dir = wdir;
        }
        (drive, dir)
    }

    fn dos_path_to_host(&self, dos_path: &str) -> Option<PathBuf> {
        use dos::filesystem::path::{LastComponent, split, walk};
        let p = split(dos_path);
        let letter = p.drive?; // только пути с явным диском
        let cfg = self
            .drivers
            .iter()
            .find(|d| d.letter.chars().next().map(|c| c.to_ascii_uppercase()) == Some(letter))?;
        let root = PathBuf::from(&cfg.path);
        walk(&root, &[], &p.comps, LastComponent::MustExist).ok()
    }

    fn join_ci(dir: &Path, name: &str) -> Option<PathBuf> {
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        let rd = std::fs::read_dir(dir).ok()?;
        for ent in rd.flatten() {
            if ent.file_name().to_string_lossy().eq_ignore_ascii_case(name) && ent.path().is_file()
            {
                return Some(ent.path());
            }
        }
        None
    }

    pub fn resolve_program_path(
        &self,
        program: &Path,
        startdir: &Path,
        workdir: &Path,
    ) -> Option<PathBuf> {
        let prog_str = program.to_string_lossy().to_string();

        // 0) программа задана DOS-путём: c:\TASM\BIN\grep.com
        if prog_str.contains('\\') || prog_str.len() >= 2 && prog_str.chars().nth(1) == Some(':') {
            if let Some(p) = self.dos_path_to_host(&prog_str) {
                if p.is_file() {
                    return Some(p);
                }
            }
        }

        // 1) обычный host-путь (например, ./app/TASM/BIN/grep.com)
        if program.exists() && program.is_file() {
            return Some(program.to_path_buf());
        }

        let name = program.file_name()?.to_string_lossy().to_string();

        // 2) startdir (host- или DOS-путь) + имя программы
        if let Some(sh) = self
            .dos_path_to_host(&startdir.to_string_lossy())
            .or_else(|| {
                if startdir.is_dir() {
                    Some(startdir.to_path_buf())
                } else {
                    None
                }
            })
        {
            if let Some(p) = Self::join_ci(&sh, &name) {
                return Some(p);
            }
        }

        if let Some(wh) = self
            .dos_path_to_host(&workdir.to_string_lossy())
            .or_else(|| {
                if workdir.is_dir() {
                    Some(workdir.to_path_buf())
                } else {
                    None
                }
            })
        {
            if let Some(p) = Self::join_ci(&wh, &name) {
                return Some(p);
            }
        }

        let names: Vec<String> = if name.contains('.') {
            let r = vec![name];
            r
        } else {
            let r = vec![
                format!("{}.COM", name),
                format!("{}.EXE", name),
                format!("{}.BAT", name),
            ];
            r
        };

        for (letter, dos_dir) in
            dos::filesystem::path::parse_search_path(self.environment.get("PATH").unwrap_or(""))
        {
            let cfg =
                match self.drivers.iter().find(|d| {
                    d.letter.chars().next().map(|c| c.to_ascii_uppercase()) == Some(letter)
                }) {
                    Some(x) => x,
                    None => continue,
                };
            let root = PathBuf::from(&cfg.path);
            // Б134: компоненты каталога, а не одна строка с '\' внутри.
            let dir_comps: Vec<&str> = dos_dir
                .split(['\\', '/'])
                .filter(|c| !c.is_empty() && *c != ".")
                .collect();
            let host_dir = match dos::filesystem::path::walk(
                &root,
                &[],
                &dir_comps,
                dos::filesystem::path::LastComponent::MustExist,
            ) {
                Ok(p) => p,
                Err(_) => continue,
            };
            for n in &names {
                if let Some(p) = Self::join_ci(&host_dir, n) {
                    return Some(p);
                }
            }
        }

        None
    }

    fn determine_program_drive_and_dir(&self, program_path: &Path) -> Option<(char, String)> {
        let canonical_program = program_path.canonicalize().ok()?;
        for driver_cfg in &self.drivers {
            let driver_path = PathBuf::from(&driver_cfg.path);
            let canonical_driver = match driver_path.canonicalize() {
                Ok(p) => p,
                Err(_) => continue,
            };
            if canonical_program.starts_with(&canonical_driver) {
                let rel_path = canonical_program.strip_prefix(&canonical_driver).ok()?;
                let parent = rel_path.parent()?;
                let dos_path = match parent.to_str() {
                    Some(s) => s,
                    None => continue,
                }
                .replace('/', "\\")
                .trim_matches(|c| c == '\\' || c == '/')
                .to_string();
                let drive_letter = driver_cfg
                    .letter
                    .chars()
                    .next()
                    .unwrap_or('C')
                    .to_ascii_uppercase();
                return Some((drive_letter, dos_path));
            }
        }
        None
    }

    fn setup_program_directory(
        &self,
        ds: &mut DosSystem,
        program: &Path,
    ) -> Result<(), Box<dyn Error>> {
        if let Some((drive, dir)) = self.determine_program_drive_and_dir(program) {
            ds.filesystem
                .set_current_directory(drive, &dir)
                .map_err(|e| format!("Failed to set current directory: {}", e))?;
            ds.filesystem.set_program_location(drive, &dir);
            log::info!("Program launched from {}:\\{}\\", drive, dir);
        } else {
            log::warn!("Could not determine program drive/directory, using root");
        }
        Ok(())
    }

    pub fn load_from_file(config: Option<PathBuf>) -> Result<Self, emu_config::ConfigError> {
        match config {
            Some(path) => emu_config::load::read(&path),
            None => {
                let path = Path::new("config.toml");
                match emu_config::load::read_if_exists::<Self>(path)? {
                    Some(app) => Ok(app),
                    None => {
                        log::info!("config.toml не найден — используются встроенные дефолты");
                        Ok(Self::default())
                    }
                }
            }
        }
    }

    fn parse_workdir(&self, workdir: &Path) -> (char, String, bool) {
        let raw = workdir.to_string_lossy().replace('/', "\\");
        let b = raw.as_bytes();
        if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
            let d = (b[0] as char).to_ascii_uppercase();
            let path = raw[2..].trim_matches(['\\', '/']).to_string();
            (d, path, true)
        } else {
            let drive = self
                .drivers
                .first()
                .and_then(|d| d.letter.chars().next())
                .unwrap_or('C');
            let path = raw.trim_matches(['\\', '/']).to_string();
            (drive, path, false)
        }
    }

    pub fn run(
        &self,
        program: PathBuf,
        startdir: PathBuf,
        workdir: PathBuf,
        no_log: bool,
        no_stdin_keys: bool,
        max_call_depth: u16,
        args: Vec<String>,
    ) -> Result<u8, Box<dyn Error>> {
        let program = self
            .resolve_program_path(&program, &startdir, &workdir)
            .unwrap_or(program);

        if !(program.exists() && program.is_file()) {
            let name = program.file_name().unwrap_or(OsStr::new("None")).display();
            return Err(format!("program: {} not found or this no file", name).into());
        }

        if Self::is_bat(&program) {
            let (drive, dir) = self.initial_dos_dir(&program, &workdir);
            let _raw = if !no_stdin_keys {
                crate::stdin_bridge::RawTerminal::try_enable()
            } else {
                None
            };
            let mut pump = |kb: &mut Keyboard| -> Result<(), String> {
                if _raw.is_some() {
                    crate::stdin_bridge::poll_keys(kb);
                }
                Ok(())
            };
            let mut display: Option<&mut dyn Display> = None;
            let code = dos::bat::run_bat(
                program,
                args,
                self.make_drivers(),
                self.machine.clone(),
                self.environment.clone(),
                drive,
                dir,
                BatConfig {
                    max_depth: max_call_depth,
                    no_stdin_keys,
                    no_log,
                },
                &mut display,
                &mut pump,
            )?;
            log::info!("Batch exited with code: {}", code);
            return Ok(code);
        }

        let mut ds = loader::load_executable(
            program.clone(),
            no_log,
            &self.machine,
            &self.environment,
            args,
        )?;
        ds.process_manager.current_psp = ds.cpu.registers.ds();
        let main_name = program
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("main")
            .to_string();

        ds.process_manager.log_prefix = main_name.clone();
        ds.process_manager.trace_enabled = !no_log;

        if !no_log {
            let log_filename = format!("logopcode_{}.txt", main_name);
            if let Ok(t) = x86::tracer::FileTracer::new(&log_filename) {
                ds.cpu.tracer = Box::new(t);
                log::info!("Main tracer created: {}", log_filename);
            }
        }
        for d in self.make_drivers() {
            ds.filesystem.add_driver(d)?;
        }
        ds.filesystem
            .set_search_path_from_env(self.environment.get("PATH").unwrap_or(""));
        self.setup_program_directory(&mut ds, &program)?;
        self.apply_workdir(&mut ds.filesystem, &workdir);
        let _raw = if !no_stdin_keys {
            crate::stdin_bridge::RawTerminal::try_enable()
        } else {
            None
        };
        loop {
            if ds.cpu.halted || ds.program_terminated {
                break;
            }
            if _raw.is_some() {
                crate::stdin_bridge::poll_keys(&mut ds.machine.keyboard);
            }
            ds.step_frame(None);
            if ds.suspended.is_some() {
                if no_stdin_keys {
                    return Err(crate::stdin_bridge::NO_STDIN_KEYS_ERR.into());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        if ds.program_terminated {
            log::info!("Program exited with code: {}", ds.exit_code);
        }
        Ok(ds.exit_code)
    }

    pub fn run_with_graphics(
        &self,
        program: PathBuf,
        startdir: PathBuf,
        workdir: PathBuf,
        no_log: bool,
        _no_stdin_keys: bool,
        max_call_depth: u16,
        args: Vec<String>,
    ) -> Result<u8, Box<dyn Error>> {
        // ✅ ТЕПЕРЬ ПЕРЕДАЕМ workdir В ПОИСК
        let program = self
            .resolve_program_path(&program, &startdir, &workdir)
            .unwrap_or(program);

        if !(program.exists() && program.is_file()) {
            let name = program.file_name().unwrap_or(OsStr::new("None")).display();
            return Err(format!("program: {} not found or this no file", name).into());
        }

        let mut window = EmuWindow::new(
            &self.title,
            self.resolution.width as usize,
            self.resolution.height as usize,
        )?;
        window.set_target_fps(60);

        if Self::is_bat(&program) {
            let (drive, dir) = self.initial_dos_dir(&program, &workdir);
            let mut pump = |_kb: &mut Keyboard| -> Result<(), String> { Ok(()) };
            let mut display: Option<&mut dyn Display> = Some(&mut window);
            let code = dos::bat::run_bat(
                program,
                args,
                self.make_drivers(),
                self.machine.clone(),
                self.environment.clone(),
                drive,
                dir,
                BatConfig {
                    max_depth: max_call_depth,
                    no_stdin_keys: false,
                    no_log,
                },
                &mut display,
                &mut pump,
            )?;
            log::info!("Batch exited with code: {}", code);
            return Ok(code);
        }

        let mut ds = loader::load_executable(
            program.clone(),
            no_log,
            &self.machine,
            &self.environment,
            args,
        )?;
        ds.process_manager.current_psp = ds.cpu.registers.ds();
        let main_name = program
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("main")
            .to_string();

        ds.process_manager.log_prefix = main_name.clone();
        ds.process_manager.trace_enabled = !no_log;
        if !no_log {
            let log_filename = format!("logopcode_{}.txt", main_name);
            if let Ok(t) = x86::tracer::FileTracer::new(&log_filename) {
                ds.cpu.tracer = Box::new(t);
                log::info!("Main tracer created: {}", log_filename);
            }
        }
        for d in self.make_drivers() {
            ds.filesystem.add_driver(d)?;
        }
        ds.filesystem
            .set_search_path_from_env(self.environment.get("PATH").unwrap_or(""));
        self.setup_program_directory(&mut ds, &program)?;
        self.apply_workdir(&mut ds.filesystem, &workdir);
        while !ds.cpu.halted && !ds.program_terminated {
            if !window.is_open() {
                break;
            }
            ds.step_frame(Some(&mut window));
        }
        if ds.program_terminated {
            log::info!("Program exited with code: {}", ds.exit_code);
        }
        Ok(ds.exit_code)
    }

    fn apply_workdir(&self, fs: &mut dos::filesystem::FileSystem, workdir: &Path) {
        let (drive, dir, explicit) = self.parse_workdir(workdir);
        if explicit || (!dir.is_empty() && dir != ".") {
            match fs.set_current_directory(drive, &dir) {
                Ok(()) => fs.set_current_drive(drive),
                Err(e) => log::warn!("workdir {}:\\{}: {}", drive, dir, e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workdir_drive_root_is_explicit() {
        let app = App::default();
        assert_eq!(
            app.parse_workdir(Path::new("C:\\")),
            ('C', String::new(), true)
        );
        assert_eq!(
            app.parse_workdir(Path::new("c:/")),
            ('C', String::new(), true)
        );
    }

    #[test]
    fn workdir_host_relative_is_not_explicit() {
        let app = App::default();
        let (_, dir, explicit) = app.parse_workdir(Path::new("./"));
        assert!(!explicit);
        assert_eq!(dir, ".");
    }

    fn tmp_cfg(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rusn_app_cfg_{}_{}.cfg", tag, std::process::id()))
    }

    /// Q143=B: явно указанный отсутствующий конфиг — фатально.
    #[test]
    fn explicit_missing_config_is_fatal() {
        let p = tmp_cfg("missing");
        let _ = std::fs::remove_file(&p);
        assert!(App::load_from_file(Some(p)).is_err());
    }

    /// Б102: битый конфиг не подменяется дефолтами.
    #[test]
    fn broken_config_is_fatal() {
        let p = tmp_cfg("broken");
        std::fs::write(&p, "title = ").unwrap();
        assert!(App::load_from_file(Some(p.clone())).is_err());
        let _ = std::fs::remove_file(&p);
    }

    /// Б99: формат определяется содержимым, а не расширением/крейтом config.
    #[test]
    fn json_config_is_accepted() {
        let p = tmp_cfg("json");
        std::fs::write(&p, r#"{"title":"J"}"#).unwrap();
        let app = App::load_from_file(Some(p.clone())).unwrap();
        assert_eq!(app.title, "J");
        let _ = std::fs::remove_file(&p);
    }

        /// Б272: -w d:\ обязан сделать D: ТЕКУЩИМ диском, а не только задать его cwd.
    #[test]
    fn workdir_switches_current_drive() {
        let root = std::env::temp_dir().join(format!("rusn_workdir_{}", std::process::id()));
        let c = root.join("C");
        let d = root.join("D");
        std::fs::create_dir_all(c.join("TASM").join("BIN")).unwrap();
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("TESTCMD.ASM"), b"x").unwrap();

        let mut app = App::default();
        app.drivers = vec![
            DriverConfig {
                letter: "C".into(),
                path: c.to_string_lossy().into_owned(),
                read_only: false,
            },
            DriverConfig {
                letter: "D".into(),
                path: d.to_string_lossy().into_owned(),
                read_only: false,
            },
        ];

        let mut fs = dos::filesystem::FileSystem::new();
        fs.set_attr_store_enabled(false);
        for drv in app.make_drivers() {
            fs.add_driver(drv).unwrap();
        }
        // имитируем setup_program_directory: программа запущена с C:\TASM\BIN
        fs.set_current_directory('C', "TASM\\BIN").unwrap();

        app.apply_workdir(&mut fs, Path::new("d:\\"));

        assert_eq!(fs.get_current_drive(), 'D', "текущий диск обязан переключиться");
        assert_eq!(fs.get_current_directory('D'), Some(""));
        assert!(
            fs.resolve_path("TESTCMD.ASM").is_ok(),
            "голое имя должно искаться на D:, а не в каталоге программы"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
