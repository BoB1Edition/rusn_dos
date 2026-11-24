// Ver: 2 File: crate/dos/src/loader/exe_header.rs
#[derive(Debug, Clone, Default)]
pub struct MzHeader {
    // Стандартная (повсеместная) часть заголовка
    pub e_sign: u16,    // подпись ZM или MZ
    pub e_cblp: u16,    // последний блок
    pub e_cp: u16,      // количество блоков/страниц
    pub e_relc: u16,    // количество релокаций
    pub e_cparhdr: u16, // размер заголовка в блоках
    pub e_minep: u16,   // мин. выделенной памяти  в блоках
    pub e_maxep: u16,   // макс. выделенной памяти в блоках
    pub ss: u16,
    pub sp: u16,
    pub e_check: u16,
    pub ip: u16,
    pub cs: u16,
    pub e_lfarlc: u16, // Сырое смещение таблицы релокаций

    // Расширенная/Дополнительная часть MZ-заголовка
    pub e_ovno: u16,         // Текущая .OVL часть
    pub e_res0x1c: [u16; 4], // линкер/компилятор или мусор
    pub e_oemid: u16,
    pub e_oeminfo: u16,
    pub e_res_0x28: [u16; 10], // линкер/компилятор/OEM/мусор
    pub e_lfanew: u32,         // Пока что равен нулю.
}

impl MzHeader {
    /// Размер файла по e_cp/e_cblp: последняя страница может быть неполной,
    /// e_cblp == 0 означает ПОЛНУЮ страницу (не пустую).
    pub fn image_file_bytes(&self) -> usize {
        let pages = self.e_cp as usize;
        if pages == 0 {
            return 0;
        }
        let last = self.e_cblp as usize;
        pages * 512 - if last != 0 { 512 - last } else { 0 }
    }

    /// Байты load module: то, что реально грузится в память.
    /// Отладочная информация/оверлеи после образа НЕ грузятся (Б74).
    pub fn load_module_len(&self) -> usize {
        self.image_file_bytes()
            .saturating_sub(self.e_cparhdr as usize * 16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hdr(cp: u16, cblp: u16, cparhdr: u16) -> MzHeader {
        MzHeader { e_cp: cp, e_cblp: cblp, e_cparhdr: cparhdr, ..Default::default() }
    }

    #[test]
    fn image_size_follows_header_not_file_length() {
        // чистый EXE: 10 полных страниц, заголовок 512
        assert_eq!(hdr(10, 0, 32).image_file_bytes(), 5120);
        assert_eq!(hdr(10, 0, 32).load_module_len(), 4608);
        // неполная последняя страница: 11 страниц, 1 байт в последней
        assert_eq!(hdr(11, 1, 32).image_file_bytes(), 5121);
        assert_eq!(hdr(11, 1, 32).load_module_len(), 4609);
        // TLINK /v: образ 5120 + 8000 байт отладки. грузить только 4608.
        let h = hdr(10, 0, 32);
        assert_eq!(h.load_module_len(), 4608, "отладочная инфа не должна грузиться");
        // оверлеи
        assert_eq!(hdr(16, 0, 32).load_module_len(), 7680);
    }
}