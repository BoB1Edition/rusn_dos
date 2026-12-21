// Ver: 25 File: ./src/app.rs
use bus::Display;
use bus::peripherals::keyboard::Keyboard;
use dos::bat::BatConfig;
use dos::{DiskDriver, loader};
use emu_config::{
    CpuConfig, DriverConfig, EnvironmentConfig, FilesystemConfig, GuiConfig, InterruptsConfig,
    LogConfig, MachineConfig, PortsConfig, ProvidersConfig, RunConfig, ShellConfig, SoundConfig,
    TimeConfig, ToolchainConfig, VideoConfig,
};
use emu_diag::{StopFormat, TraceFormat};
use gui::EmuWindow;
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    ffi::OsStr,
    path::{Path, PathBuf},
};

const AUTO_DRIVE_LETTER: char = 'R';

#[derive(Debug, Clone)]
struct MountPlan {
    drivers: Vec<DiskDriver>,
    drive: char,
    dir: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct App {
    pub config_version: u32,
    pub title: String,
    pub cpu: CpuConfig,
    pub machine: MachineConfig,
    pub video: VideoConfig,
    pub sound: SoundConfig,
    pub filesystem: FilesystemConfig,
    pub shell: ShellConfig,
    pub time: TimeConfig,
    pub providers: ProvidersConfig,
    pub interrupts: InterruptsConfig,
    pub ports: PortsConfig,
    pub run: RunConfig,
    pub toolchain: ToolchainConfig,
    pub log: LogConfig,
    pub gui: GuiConfig,
    pub drivers: Vec<DriverConfig>,
    pub environment: EnvironmentConfig,
}

fn default_title() -> String {
    "rust_dos".to_string()
}

impl Default for App {
    fn default() -> Self {
        Self {
            config_version: emu_config::CONFIG_VERSION,
            title: default_title(),
            cpu: CpuConfig::default(),
            machine: MachineConfig::default(),
            video: VideoConfig::default(),
            sound: SoundConfig::default(),
            filesystem: FilesystemConfig::default(),
            shell: ShellConfig::default(),
            time: TimeConfig::default(),
            providers: ProvidersConfig::default(),
            interrupts: InterruptsConfig::default(),
            ports: PortsConfig::default(),
            run: RunConfig::default(),
            toolchain: ToolchainConfig::default(),
            log: LogConfig::default(),
            gui: GuiConfig::default(),
            drivers: vec![DriverConfig::default()],
            environment: EnvironmentConfig::default(),
        }
    }
}

fn trace_file(dir: &str, name: &str) -> Option<PathBuf> {
    let dir = Path::new(dir);
    if let Err(e) = std::fs::create_dir_all(dir) {
        log::warn!("trace_dir '{}': {} — трасса отключена", dir.display(), e);
        return None;
    }
    Some(dir.join(format!("logopcode_{name}.txt")))
}

fn host_exit_code(ds: &dos::DosSystem) -> u8 {
    if ds.program_terminated {
        ds.exit_code
    } else if ds.cpu.stop.is_some() {
        emu_diag::EXIT_EMULATOR_STOP
    } else {
        0
    }
}

impl App {
    fn cpu_model(&self) -> Result<x86::model::CpuModel, Box<dyn Error>> {
        x86::model::CpuModel::parse(&self.cpu.model)
            .ok_or_else(|| format!("unknown cpu model: '{}'", self.cpu.model).into())
    }
    fn trace_format(&self) -> Result<TraceFormat, Box<dyn Error>> {
        TraceFormat::parse(&self.log.log_format)
            .ok_or_else(|| format!("unknown log_format: '{}'", self.log.log_format).into())
    }

    fn stop_format(&self) -> Result<StopFormat, Box<dyn Error>> {
        StopFormat::parse(&self.log.stop_report)
            .ok_or_else(|| format!("unknown stop_report: '{}'", self.log.stop_report).into())
    }
    pub fn validate(&self) -> Result<(), emu_config::ConfigError> {
        self.filesystem.validate()?;
        self.shell.validate()?;
        self.video.validate()?;
        self.time.validate()?;
        if let Some(d) = &self.time.base_date {
            if dos::calendar::parse_date(d).is_none() {
                return Err(emu_config::ConfigError::Validation(format!(
                    "[time] base_date = \"{d}\" недопустимо; ожидается YYYY-MM-DD в 1980..2107"
                )));
            }
        }
        self.interrupts.validate()?;
        self.log.validate()?;
        self.run.validate()?;
        self.cpu_model()
            .map_err(|e| emu_config::ConfigError::Validation(e.to_string()))?;
        self.trace_format()
            .map_err(|e| emu_config::ConfigError::Validation(e.to_string()))?;
        self.stop_format()
            .map_err(|e| emu_config::ConfigError::Validation(e.to_string()))?;
        Ok(())
    }
    fn honored_drivers(&self) -> Vec<&DriverConfig> {
        self.drivers
            .iter()
            .filter(|c| {
                let l = c.letter.chars().next().map(|x| x.to_ascii_uppercase());
                if l == Some(AUTO_DRIVE_LETTER) && !c.mount_system {
                    log::info!("диск R: объявлен без mount_system = true — не монтируется");
                    false
                } else {
                    true
                }
            })
            .collect()
    }

    fn to_disk_drivers(cfgs: &[&DriverConfig]) -> Vec<DiskDriver> {
        cfgs.iter()
            .filter_map(|c| {
                c.letter.chars().next().map(|l| DiskDriver {
                    letter: l.to_ascii_uppercase(),
                    root_path: PathBuf::from(&c.path),
                    read_only: c.read_only,
                })
            })
            .collect()
    }

    #[cfg(test)]
    fn make_drivers(&self) -> Vec<DiskDriver> {
        Self::to_disk_drivers(&self.honored_drivers())
    }

    /// Поиск программы среди смонтированных дисков.
    /// Все `?` внутри цикла заменены на continue (класс Б139/Б238).
    fn locate_program(cfgs: &[&DriverConfig], program_path: &Path) -> Option<(char, String)> {
        let canonical_program = program_path.canonicalize().ok()?;
        for c in cfgs {
            let canonical_driver = match PathBuf::from(&c.path).canonicalize() {
                Ok(p) => p,
                Err(_) => continue,
            };
            if !canonical_program.starts_with(&canonical_driver) {
                continue;
            }
            let rel = match canonical_program.strip_prefix(&canonical_driver) {
                Ok(p) => p,
                Err(_) => continue,
            };
            let parent = match rel.parent() {
                Some(p) => p,
                None => continue,
            };
            let dos = match parent.to_str() {
                Some(s) => s,
                None => continue,
            }
            .replace('/', "\\")
            .trim_matches(['\\', '/'])
            .to_string();
            let letter = c.letter.chars().next().unwrap_or('C').to_ascii_uppercase();
            return Some((letter, dos));
        }
        None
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

    fn dos_path_to_host(&self, dos_path: &str) -> Option<PathBuf> {
        use dos::filesystem::path::{LastComponent, split, walk};
        let p = split(dos_path);
        let letter = p.drive?; // только пути с явным диском
        let cfg = self
            .honored_drivers()
            .into_iter()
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
        if prog_str.contains('\\') || prog_str.len() >= 2 && prog_str.chars().nth(1) == Some(':') {
            if let Some(p) = self.dos_path_to_host(&prog_str) {
                if p.is_file() {
                    return Some(p);
                }
            }
        }

        if program.exists() && program.is_file() {
            return Some(program.to_path_buf());
        }

        let name = program.file_name()?.to_string_lossy().to_string();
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
                match self.honored_drivers().into_iter().find(|d| {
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

    pub fn load_from_file(config: Option<PathBuf>) -> Result<Self, emu_config::ConfigError> {
        let app = match config {
            Some(path) => emu_config::load::read(&path)?,
            None => {
                let path = Path::new("config.toml");
                match emu_config::load::read_if_exists::<Self>(path)? {
                    Some(app) => app,
                    None => {
                        log::info!("config.toml не найден — используются встроенные дефолты");
                        Self::default()
                    }
                }
            }
        };
        if app.config_version != emu_config::CONFIG_VERSION {
            return Err(emu_config::ConfigError::Validation(format!(
                "config_version = {} не поддерживается (ожидается {})",
                app.config_version,
                emu_config::CONFIG_VERSION
            )));
        }
        app.validate()?;
        Ok(app)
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
                .honored_drivers()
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

        let plan = self.mount_plan(&program)?;
        let model = self.cpu_model()?;
        let trace = !no_log && self.log.trace_opcodes;
        let trace_fmt = self.trace_format()?;
        let stop_fmt = self.stop_format()?;
        if Self::is_bat(&program) {
            let (drive, dir) = self.initial_dos_dir(&plan, &workdir);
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
            let trace_dir = self.log.trace_dir.clone();
            let cpu_factory = move || -> Result<x86::cpu::X86Cpu, Box<dyn std::error::Error>> {
                let mut c = loader::make_cpu(true)?;
                c.set_model(model);
                c.set_stop_format(stop_fmt);
                if trace {
                    if let Some(p) = trace_file(&trace_dir, "bat") {
                        if let Ok(t) =
                            x86::tracer::FileTracer::with_format(&p.to_string_lossy(), trace_fmt)
                        {
                            c.tracer = Box::new(t);
                        }
                    }
                }
                Ok(c)
            };
            let out = dos::bat::run_bat(
                program,
                args,
                plan.drivers.clone(),
                self.machine.clone(),
                self.environment.clone(),
                drive,
                dir,
                BatConfig {
                    max_depth: max_call_depth,
                    no_stdin_keys,
                    no_log,
                    fs: self.filesystem.clone(),
                    time: self.time.clone(),
                },
                Box::new(cpu_factory),
                &mut display,
                &mut pump,
            )?;
            log::info!("Batch exited with code: {}", out.code);
            return Ok(if out.emulator_stopped {
                emu_diag::EXIT_EMULATOR_STOP
            } else {
                out.code
            });
        }

        let mut cpu = loader::make_cpu(true)?;
        cpu.set_model(model);
        cpu.set_stop_format(stop_fmt);
        let mut ds = loader::load_executable(
            program.clone(),
            cpu,
            &self.machine,
            &self.time,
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
        ds.process_manager.trace_enabled = trace;
        if trace {
            if let Some(p) = trace_file(&self.log.trace_dir, &main_name) {
                match x86::tracer::FileTracer::with_format(&p.to_string_lossy(), trace_fmt) {
                    Ok(t) => {
                        ds.cpu.tracer = Box::new(t);
                        log::info!(
                            "Main tracer created: {} (format={})",
                            p.display(),
                            trace_fmt
                        );
                    }
                    Err(e) => log::warn!("tracer {}: {}", p.display(), e),
                }
            }
        }
        self.apply_mount_plan(&mut ds.filesystem, &plan)?;
        ds.filesystem
            .set_search_path_from_env(self.environment.get("PATH").unwrap_or(""));
        self.apply_workdir(&mut ds.filesystem, &workdir);
        let raw = if !no_stdin_keys {
            crate::stdin_bridge::RawTerminal::try_enable()
        } else {
            None
        };
        let mut pacer = emu_host::FramePacer::new(self.time.fps);
        loop {
            if ds.cpu.is_stopped() || ds.program_terminated {
                break;
            }
            if raw.is_some() {
                crate::stdin_bridge::poll_keys(&mut ds.machine.keyboard);
            }
            ds.step_frame(None);
            if ds.suspended.is_some() && no_stdin_keys {
                return Err(crate::stdin_bridge::NO_STDIN_KEYS_ERR.into());
            }
            pacer.wait();
        }
        if ds.program_terminated {
            log::info!("Program exited with code: {}", ds.exit_code);
        }
        Ok(host_exit_code(&ds))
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
        let program = self
            .resolve_program_path(&program, &startdir, &workdir)
            .unwrap_or(program);

        if !(program.exists() && program.is_file()) {
            let name = program.file_name().unwrap_or(OsStr::new("None")).display();
            return Err(format!("program: {} not found or this no file", name).into());
        }
        let plan = self.mount_plan(&program)?;
        let model = self.cpu_model()?;
        let trace = !no_log && self.log.trace_opcodes;
        let trace_fmt = self.trace_format()?;
        let stop_fmt = self.stop_format()?;
        let mut window = EmuWindow::new(
            &self.title,
            self.video.width as usize,
            self.video.height as usize,
        )?;

        if Self::is_bat(&program) {
            let (drive, dir) = self.initial_dos_dir(&plan, &workdir);
            let mut pump = |_kb: &mut Keyboard| -> Result<(), String> { Ok(()) };
            let mut display: Option<&mut dyn Display> = Some(&mut window);
            let trace_dir = self.log.trace_dir.clone();
            let cpu_factory = move || -> Result<x86::cpu::X86Cpu, Box<dyn std::error::Error>> {
                let mut c = loader::make_cpu(true)?;
                c.set_model(model);
                c.set_stop_format(stop_fmt);
                if trace {
                    if let Some(p) = trace_file(&trace_dir, "bat") {
                        if let Ok(t) =
                            x86::tracer::FileTracer::with_format(&p.to_string_lossy(), trace_fmt)
                        {
                            c.tracer = Box::new(t);
                        }
                    }
                }
                Ok(c)
            };
            let out = dos::bat::run_bat(
                program,
                args,
                plan.drivers.clone(),
                self.machine.clone(),
                self.environment.clone(),
                drive,
                dir,
                BatConfig {
                    max_depth: max_call_depth,
                    no_stdin_keys: false,
                    no_log,
                    fs: self.filesystem.clone(),
                    time: self.time.clone(),
                },
                Box::new(cpu_factory),
                &mut display,
                &mut pump,
            )?;
            log::info!("Batch exited with code: {}", out.code);
            return Ok(if out.emulator_stopped {
                emu_diag::EXIT_EMULATOR_STOP
            } else {
                out.code
            });
        }

        let mut cpu = loader::make_cpu(true)?;
        cpu.set_model(model);
        cpu.set_stop_format(stop_fmt);
        let mut ds = loader::load_executable(
            program.clone(),
            cpu,
            &self.machine,
            &self.time,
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
        ds.process_manager.trace_enabled = trace;
        if trace {
            if let Some(p) = trace_file(&self.log.trace_dir, &main_name) {
                match x86::tracer::FileTracer::with_format(&p.to_string_lossy(), trace_fmt) {
                    Ok(t) => {
                        ds.cpu.tracer = Box::new(t);
                        log::info!(
                            "Main tracer created: {} (format={})",
                            p.display(),
                            trace_fmt
                        );
                    }
                    Err(e) => log::warn!("tracer {}: {}", p.display(), e),
                }
            }
        }
        self.apply_mount_plan(&mut ds.filesystem, &plan)?;
        ds.filesystem
            .set_search_path_from_env(self.environment.get("PATH").unwrap_or(""));
        self.apply_workdir(&mut ds.filesystem, &workdir);
        let mut pacer = emu_host::FramePacer::new(self.time.fps);
        while !ds.cpu.is_stopped() && !ds.program_terminated {
            if !window.is_open() {
                break;
            }
            ds.step_frame(Some(&mut window));
            pacer.wait();
        }
        if ds.program_terminated {
            log::info!("Program exited with code: {}", ds.exit_code);
        }
        Ok(host_exit_code(&ds))
    }

    fn apply_workdir(&self, fs: &mut dos::filesystem::FileSystem, workdir: &Path) {
        let raw = workdir.to_string_lossy().replace('/', "\\");
        let b = raw.as_bytes();
        let drive_rel = b.len() >= 2
            && b[1] == b':'
            && b[0].is_ascii_alphabetic()
            && !raw[2..].starts_with('\\');
        let (drive, dir, explicit) = self.parse_workdir(workdir);
        if explicit || (!dir.is_empty() && dir != ".") {
            let dir = if drive_rel {
                let base = fs.get_current_directory(drive).unwrap_or("");
                let bv: Vec<&str> = base
                    .split(['\\', '/'])
                    .filter(|c| !c.is_empty() && *c != ".")
                    .collect();
                let av: Vec<&str> = dir
                    .split(['\\', '/'])
                    .filter(|c| !c.is_empty() && *c != ".")
                    .collect();
                dos::filesystem::path::normalize_dos(&bv, &av).join("\\")
            } else {
                dir
            };
            match fs.set_current_directory(drive, &dir) {
                Ok(()) => fs.set_current_drive(drive),
                Err(e) => log::warn!("workdir {}:\\{}: {}", drive, dir, e),
            }
        }
    }

    fn initial_dos_dir(&self, plan: &MountPlan, workdir: &Path) -> (char, String) {
        let (mut drive, mut dir) = (plan.drive, plan.dir.clone());
        let (wd, wdir, explicit) = self.parse_workdir(workdir);
        if explicit || (!wdir.is_empty() && wdir != ".") {
            drive = wd;
            dir = wdir;
        }
        (drive, dir)
    }
    fn mount_plan(&self, program: &Path) -> Result<MountPlan, Box<dyn Error>> {
        let honored = self.honored_drivers();
        let mut drivers = Self::to_disk_drivers(&honored);

        if let Some((drive, dir)) = Self::locate_program(&honored, program) {
            return Ok(MountPlan {
                drivers,
                drive,
                dir,
            });
        }

        let root = match program.parent().filter(|p| !p.as_os_str().is_empty()) {
            Some(p) => p.canonicalize().unwrap_or_else(|_| p.to_path_buf()),
            None => std::env::current_dir()?,
        };
        let taken = |l: char| drivers.iter().any(|d| d.letter == l);
        let r_declared = self.drivers.iter().any(|c| {
            c.letter.chars().next().map(|x| x.to_ascii_uppercase()) == Some(AUTO_DRIVE_LETTER)
        });

        let letter = if !taken('C') {
            'C'
        } else if !taken(AUTO_DRIVE_LETTER) && !r_declared {
            AUTO_DRIVE_LETTER
        } else {
            return Err(format!(
                "программа '{}' вне смонтированных дисков; авто-монтирование невозможно: \
                 C: занят, R: объявлен без mount_system или уже смонтирован",
                program.display()
            )
            .into());
        };

        log::info!("auto-mount {}:\\ -> {} (read-only)", letter, root.display());
        drivers.push(DiskDriver {
            letter,
            root_path: root,
            read_only: true,
        });
        Ok(MountPlan {
            drivers,
            drive: letter,
            dir: String::new(),
        })
    }

    fn apply_mount_plan(
        &self,
        fs: &mut dos::filesystem::FileSystem,
        plan: &MountPlan,
    ) -> Result<(), Box<dyn Error>> {
        fs.apply_config(&self.filesystem);
        for d in &plan.drivers {
            fs.add_driver(d.clone())?;
        }
        fs.set_current_directory(plan.drive, &plan.dir)
            .map_err(|e| format!("Failed to set current directory: {}", e))?;
        fs.set_current_drive(plan.drive);
        fs.set_program_location(plan.drive, &plan.dir);
        log::info!("Program launched from {}:\\{}\\", plan.drive, plan.dir);
        Ok(())
    }

    pub fn upsert_mount(&mut self, spec: &str) -> Result<(), String> {
        let (lhs, ro) = match spec.rsplit_once(',') {
            Some((l, "ro")) => (l, true),
            Some((l, "rw")) => (l, false),
            _ => (spec, false),
        };
        let (letter, path) = lhs
            .split_once('=')
            .ok_or_else(|| format!("--mount: ожидается X=PATH[,ro|rw], получено '{spec}'"))?;
        let mut ch = letter.chars();
        let l = ch
            .next()
            .filter(|c| c.is_ascii_alphabetic())
            .ok_or_else(|| format!("--mount: неверная буква в '{spec}'"))?;
        if ch.next().is_some() || path.is_empty() {
            return Err(format!("--mount: неверная спецификация '{spec}'"));
        }
        let l = l.to_ascii_uppercase();
        let drv = DriverConfig {
            letter: l.to_string(),
            path: path.to_string(),
            read_only: ro,
            mount_system: l == AUTO_DRIVE_LETTER,
        };
        if let Some(ex) = self
            .drivers
            .iter_mut()
            .find(|d| d.letter.chars().next().map(|c| c.to_ascii_uppercase()) == Some(l))
        {
            *ex = drv;
        } else {
            self.drivers.push(drv);
        }
        Ok(())
    }

    pub fn run_window(&self) -> Result<u8, Box<dyn Error>> {
        let mut window = EmuWindow::new(
            &self.title,
            self.video.width as usize,
            self.video.height as usize,
        )?;
        let mut pacer = emu_host::FramePacer::new(self.time.fps);
        while window.is_open() {
            window.pump_events();
            pacer.wait();
        }
        Ok(0)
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
                mount_system: false,
            },
            DriverConfig {
                letter: "D".into(),
                path: d.to_string_lossy().into_owned(),
                read_only: false,
                mount_system: false,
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

        assert_eq!(
            fs.get_current_drive(),
            'D',
            "текущий диск обязан переключиться"
        );
        assert_eq!(fs.get_current_directory('D'), Some(""));
        assert!(
            fs.resolve_path("TESTCMD.ASM").is_ok(),
            "голое имя должно искаться на D:, а не в каталоге программы"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
    /// Б240: отсутствующая секция берётся из App::default(), а не из типа поля.
    #[test]
    fn missing_drivers_come_from_app_default() {
        let app: App = emu_config::load::parse("title = \"X\"").unwrap();
        let def = App::default();
        assert_eq!(app.title, "X");
        assert_eq!(
            app.drivers.len(),
            def.drivers.len(),
            "без секции [[drivers]] диски не должны исчезать"
        );
        assert_eq!(app.drivers[0].letter, def.drivers[0].letter);
        assert_eq!(app.drivers[0].path, def.drivers[0].path);
        assert_eq!(app.drivers[0].read_only, def.drivers[0].read_only);
    }

    /// Явный пустой список — выбор пользователя, а не «не задано».
    #[test]
    fn explicit_empty_drivers_stay_empty() {
        let app: App = emu_config::load::parse("drivers = []").unwrap();
        assert!(app.drivers.is_empty());
    }

    /// Окружение по умолчанию — из Default, а не пустая карта.
    #[test]
    fn missing_environment_comes_from_default() {
        let app: App = emu_config::load::parse("title = \"Y\"").unwrap();
        assert_eq!(
            app.environment.get("PATH"),
            EnvironmentConfig::default().get("PATH")
        );
    }

    fn mount_tree(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rusn_mount_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("app").join("xcom")).unwrap();
        std::fs::create_dir_all(p.join("app").join("TASM").join("BIN")).unwrap();
        std::fs::create_dir_all(p.join("test")).unwrap();
        std::fs::write(p.join("app").join("xcom").join("intro.exe"), b"MZ").unwrap();
        std::fs::write(
            p.join("app").join("TASM").join("BIN").join("tasm.exe"),
            b"MZ",
        )
        .unwrap();
        std::fs::write(p.join("test").join("test.exe"), b"MZ").unwrap();
        p
    }

    fn drv(letter: &str, path: &Path, read_only: bool, mount_system: bool) -> DriverConfig {
        DriverConfig {
            letter: letter.into(),
            path: path.to_string_lossy().into_owned(),
            read_only,
            mount_system,
        }
    }

    /// Сценарий 1: дисков нет → авто C: в каталог программы, read-only.
    #[test]
    fn auto_mounts_c_when_no_disks() {
        let t = mount_tree("c");
        let mut app = App::default();
        app.drivers = vec![];
        let prog = t.join("app").join("xcom").join("intro.exe");
        let plan = app.mount_plan(&prog).expect("auto-mount C:");
        assert_eq!(plan.drive, 'C');
        assert_eq!(plan.dir, "");
        assert_eq!(plan.drivers.len(), 1);
        assert!(
            plan.drivers[0].read_only,
            "Q156: авто-диск только для чтения"
        );
        assert_eq!(
            plan.drivers[0].root_path,
            t.join("app").join("xcom").canonicalize().unwrap()
        );
        let _ = std::fs::remove_dir_all(&t);
    }

    /// Сценарий 2: программа внутри смонтированного диска — авто-монтирования нет.
    /// Заодно: mount_system на C: игнорируется (Q153=A).
    #[test]
    fn no_auto_mount_inside_mounted_drive() {
        let t = mount_tree("inside");
        let mut app = App::default();
        app.drivers = vec![drv("C", &t.join("app"), false, false)];
        let prog = t.join("app").join("TASM").join("BIN").join("tasm.exe");
        let plan = app.mount_plan(&prog).unwrap();
        assert_eq!(plan.drivers.len(), 1, "лишний диск не добавлен");
        assert_eq!(plan.drive, 'C');
        assert_eq!(plan.dir, "TASM\\BIN");
        let _ = std::fs::remove_dir_all(&t);
    }

    /// Сценарий 3: C: занят → авто R: в каталог программы.
    #[test]
    fn auto_mounts_r_when_c_taken() {
        let t = mount_tree("r");
        let mut app = App::default();
        app.drivers = vec![drv("C", &t.join("app"), false, false)];
        let prog = t.join("test").join("test.exe");
        let plan = app.mount_plan(&prog).unwrap();
        assert_eq!(plan.drive, 'R');
        assert_eq!(plan.dir, "");
        assert_eq!(plan.drivers.len(), 2);
        let auto = plan.drivers.iter().find(|d| d.letter == 'R').unwrap();
        assert!(auto.read_only);
        assert_eq!(auto.root_path, t.join("test").canonicalize().unwrap());
        let _ = std::fs::remove_dir_all(&t);
    }

    /// Сценарий 4: R: объявлен без флага → не монтируется, запуск падает.
    #[test]
    fn declared_r_without_flag_blocks_launch() {
        let t = mount_tree("noflag");
        let mut app = App::default();
        app.drivers = vec![
            drv("C", &t.join("app"), false, false),
            drv("R", &t.join("test"), false, false),
        ];
        assert_eq!(app.make_drivers().len(), 1, "R: без флага не монтируется");
        let prog = t.join("test").join("test.exe");
        assert!(app.mount_plan(&prog).is_err(), "запуск обязан упасть");
        let _ = std::fs::remove_dir_all(&t);
    }

    /// Сценарий 5: R: с флагом используется как обычный диск.
    #[test]
    fn declared_r_with_flag_is_used() {
        let t = mount_tree("flag");
        let mut app = App::default();
        app.drivers = vec![
            drv("C", &t.join("app"), false, false),
            drv("R", &t.join("test"), false, true),
        ];
        let prog = t.join("test").join("test.exe");
        let plan = app.mount_plan(&prog).unwrap();
        assert_eq!(plan.drive, 'R');
        assert_eq!(plan.dir, "");
        assert_eq!(plan.drivers.len(), 2, "авто-диск не добавлен");
        let r = plan.drivers.iter().find(|d| d.letter == 'R').unwrap();
        assert!(
            !r.read_only,
            "read_only берётся из конфига, а не форсируется"
        );
        let _ = std::fs::remove_dir_all(&t);
    }
    #[test]
    fn missing_cpu_section_comes_from_default() {
        let app: App = emu_config::load::parse("title = \"X\"").unwrap();
        assert_eq!(app.cpu, CpuConfig::default());
    }

    #[test]
    fn cpu_section_is_read_from_config() {
        let app: App = emu_config::load::parse("[cpu]\nmodel = \"i80386\"\nfpu = false").unwrap();
        assert_eq!(app.cpu.model, "i80386");
        assert!(!app.cpu.fpu);
    }

    #[test]
    fn unknown_cpu_model_is_fatal() {
        let mut app = App::default();
        app.cpu.model = "z80".into();
        assert!(app.cpu_model().is_err());
        app.cpu.model = "i80386".into();
        assert_eq!(app.cpu_model().unwrap(), x86::model::CpuModel::I80386);
    }
    /// Q164: неизвестная секция фатальна.
    #[test]
    fn unknown_section_is_fatal() {
        assert!(emu_config::load::parse::<App>("[resolution]\nwidth = 1024\n").is_err());
        assert!(emu_config::load::parse::<App>("[gui]\nwidth = 1024\n").is_err());
    }

    /// Q163: старая версия конфига не принимается.
    #[test]
    fn wrong_config_version_is_fatal() {
        let p = tmp_cfg("ver");
        std::fs::write(&p, "config_version = 1\n").unwrap();
        assert!(App::load_from_file(Some(p.clone())).is_err());
        let _ = std::fs::remove_file(&p);
    }

    /// Целевая схема: все секции принимаются, размер окна из [video].
    #[test]
    fn target_schema_parses() {
        let text = r#"
config_version = 2
[cpu]
model = "i80386"
[video]
width = 1024
height = 768
[filesystem]
open_search = "append"
[shell]
exe_search = ["cwd", "path"]
[toolchain]
tasm_dir = "./app/TASM/BIN"
[gui]
show_stop_panel = false
"#;
        let app: App = emu_config::load::parse(text).unwrap();
        assert_eq!(app.video.width, 1024);
        assert_eq!(app.cpu.model, "i80386");
        assert_eq!(app.filesystem.open_search, "append");
        assert!(!app.gui.show_stop_panel);
        assert_eq!(app.machine, MachineConfig::default());
    }

    #[test]
    fn invalid_dictionary_value_is_fatal() {
        let p = tmp_cfg("dict");
        std::fs::write(&p, "[filesystem]\nopen_search = \"apend\"\n").unwrap();
        let e = App::load_from_file(Some(p.clone())).unwrap_err();
        assert!(e.to_string().contains("open_search"), "{e}");
        let _ = std::fs::remove_file(&p);
    }
    #[test]
    fn zero_window_size_is_fatal() {
        let p = tmp_cfg("zero");
        std::fs::write(&p, "[video]\nwidth = 0\n").unwrap();
        let e = App::load_from_file(Some(p.clone())).unwrap_err();
        assert!(e.to_string().contains("width"), "{e}");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn unknown_cpu_model_is_fatal_at_load() {
        let p = tmp_cfg("model");
        std::fs::write(&p, "[cpu]\nmodel = \"z80\"\n").unwrap();
        let e = App::load_from_file(Some(p.clone())).unwrap_err();
        assert!(e.to_string().contains("z80"), "{e}");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn mount_plan_applies_filesystem_config() {
        let t = mount_tree("fscfg");
        let mut app = App::default();
        app.drivers = vec![drv("C", &t.join("app"), false, false)];
        app.filesystem.open_search = "append".into();
        let prog = t.join("app").join("TASM").join("BIN").join("tasm.exe");
        let plan = app.mount_plan(&prog).unwrap();
        let mut fs = dos::filesystem::FileSystem::new();
        app.apply_mount_plan(&mut fs, &plan).unwrap();
        assert_eq!(fs.open_search(), dos::filesystem::OpenSearch::Append);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn log_formats_are_parsed_with_aliases() {
        let app: App =
            emu_config::load::parse("[log]\nlog_format = \" FIX \"\nstop_report = \"JSON\"")
                .unwrap();
        assert_eq!(app.trace_format().unwrap(), TraceFormat::Fixed);
        assert_eq!(app.stop_format().unwrap(), StopFormat::Json);
    }

    #[test]
    fn unknown_log_format_is_fatal_at_load() {
        let p = tmp_cfg("logfmt");
        std::fs::write(&p, "[log]\nlog_format = \"nope\"\n").unwrap();
        let e = App::load_from_file(Some(p.clone())).unwrap_err();
        assert!(e.to_string().contains("nope"), "{e}");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn unknown_stop_report_is_fatal_at_load() {
        let p = tmp_cfg("stopfmt");
        std::fs::write(&p, "[log]\nstop_report = \"xml\"\n").unwrap();
        let e = App::load_from_file(Some(p.clone())).unwrap_err();
        assert!(e.to_string().contains("xml"), "{e}");
        let _ = std::fs::remove_file(&p);
    }

    /// Q169=B: каталог создаётся, имя файла — по программе.
    #[test]
    fn trace_file_creates_dir_and_names_file() {
        let dir = std::env::temp_dir().join(format!("rusn_trace_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = trace_file(&dir.to_string_lossy(), "tasm").expect("каталог должен создаться");
        assert!(dir.is_dir());
        assert_eq!(
            p.file_name().unwrap().to_string_lossy(),
            "logopcode_tasm.txt"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Каталог не создаётся (путь внутри обычного файла) → None, а не паника.
    #[test]
    fn trace_file_returns_none_when_dir_uncreatable() {
        let p = tmp_cfg("tracedir");
        std::fs::write(&p, "x").unwrap();
        let bad = p.join("sub");
        assert!(trace_file(&bad.to_string_lossy(), "x").is_none());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn upsert_mount_overrides_and_ro() {
        let mut app = App::default();
        app.drivers = vec![drv("C", Path::new("./app"), false, false)];
        app.upsert_mount("C=./other,ro").unwrap();
        assert_eq!(app.drivers.len(), 1);
        assert_eq!(app.drivers[0].path, "./other");
        assert!(app.drivers[0].read_only);
        app.upsert_mount("R=./test").unwrap();
        let r = app.drivers.iter().find(|d| d.letter == "R").unwrap();
        assert!(r.mount_system, "явный CLI-mount R: = разрешение");
        assert!(!r.read_only);
    }

    #[test]
    fn upsert_mount_rejects_bad_spec() {
        let mut app = App::default();
        assert!(app.upsert_mount("C").is_err());
        assert!(app.upsert_mount("1=./x").is_err());
        assert!(app.upsert_mount("C=").is_err());
    }

    #[test]
    fn wrong_pic_base_is_fatal_at_load() {
        let p = tmp_cfg("picbase");
        std::fs::write(&p, "[interrupts]\npic_master_base = 16\n").unwrap();
        let e = App::load_from_file(Some(p.clone())).unwrap_err();
        assert!(e.to_string().contains("pic_master_base"), "{e}");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn host_exit_code_separates_stop_from_success() {
        use bus::Motherboard;
        let mut ds = dos::DosSystem::new(
            Motherboard::new(0x40000, x86::model::CpuModel::default().cpu_hz_nz()),
            x86::cpu::X86Cpu::new(),
            MachineConfig::default(),
            TimeConfig::default(),
            EnvironmentConfig::default(),
        );
        // ещё ничего не завершилось (окно закрыто / внешний break)
        assert_eq!(host_exit_code(&ds), 0);
        // программа вернула свой код
        ds.program_terminated = true;
        ds.exit_code = 3;
        assert_eq!(host_exit_code(&ds), 3);
        // эмулятор сдался: отчёт есть, program_terminated нет
        ds.program_terminated = false;
        ds.exit_code = 0;
        x86::stop::halt(&mut ds.cpu, emu_diag::StopKind::Opcode, "test");
        assert_eq!(host_exit_code(&ds), emu_diag::EXIT_EMULATOR_STOP);
        assert_ne!(
            host_exit_code(&ds),
            0,
            "пробел эмулятора не должен выглядеть успехом"
        );
    }
}
