//! Turkish, found by the English text: the calls to t() stay as upstream writes them. Words as in Windows 11.
pub const TR: &[(&str, &str)] = &[
    ("{}%", "%{}"), ("Volume ", "Ses "), ("No audio", "Ses yok"), ("Now playing", "Şimdi çalıyor"), ("Paused", "Duraklatıldı"),
    ("YouTube Music bar", "YouTube Music çubuğu"),

    // menu
    ("Style: match the bar", "Stil: Çubukla aynı"),
    ("Style: Glass", "Stil: Cam"),
    ("Use album color", "Albüm rengini kullan"),
    ("Preview on hover", "Üzerine gelindiğinde önizle"),
    ("Compact mode", "Kompakt mod"),
    ("Browsers and other players", "Tarayıcılar ve diğer oynatıcılar"),
    ("Keyboard shortcuts", "Klavye kısayolları"),
    ("Hide when idle for", "Boştayken şu süre sonunda gizle"),
    ("10 seconds", "10 saniye"), ("30 seconds", "30 saniye"), ("1 minute", "1 dakika"), ("Never", "Hiçbir zaman"),
    ("Show on", "Şurada göster"),
    ("All monitors", "Tüm monitörler"), ("Primary only", "Yalnızca ana monitör"), ("Others only", "Yalnızca diğer monitörler"),
    ("3D backdrop", "3B arka plan"),
    ("Off", "Kapalı"), ("Calm", "Sakin"), ("Strong", "Güçlü"), ("Still", "Hareketsiz"),
    ("Background", "Duvar kağıdı"),
    ("Scenery", "Manzara"), ("Picture…", "Resim…"), ("Album art", "Albüm kapağı"), ("Original", "Özgün"),
    ("Title effect", "Başlık efekti"),
    ("Neon", "Neon"), ("Flame", "Alev"), ("Glossy", "Parlak"), ("Change every track", "Her parçada değiştir"),
    ("Customize…", "Özelleştir…"),
    ("Reset position", "Konumu sıfırla"),
    ("Close widget", "Pencere öğesini kapat"),
    ("YouTube Music bar · by jefimdev", "YouTube Music çubuğu · geliştiren: jefimdev"),

    // Customize window
    ("YouTube Music bar · Customize", "YouTube Music çubuğu · Özelleştirme"),
    ("Choose a picture", "Resim seçin"), ("Pictures", "Resimler"),
    ("With the 3D backdrop on, changes show on the desktop right away. Minimize other windows to watch them.", "3B arka plan açıkken değişiklikler masaüstünde hemen görünür. Görmek için diğer pencereleri simge durumuna küçültün."),
    ("General", "Genel"),
    ("Color", "Renk"), ("From the album art", "Albüm kapağından"), ("Color code", "Renk kodu"),
    ("Reset positions", "Konumları sıfırla"),
    ("Type", "Tür"), ("Choose picture…", "Resim seç…"),
    ("Picture size", "Resim boyutu"), ("Fill the screen", "Ekranı doldur"), ("Show it whole", "Ekrana sığdır"), ("Actual size", "Gerçek boyut"),
    ("Darken", "Karartma"), ("Blur", "Bulanıklık"),
    ("Track title", "Parça başlığı"),
    ("With the effect off, the title, ring and spheres are hidden.", "Efekt kapalıyken başlık, halka ve küreler gizlenir."),
    ("Effect", "Efekt"), ("Size", "Boyut"), ("Left / right", "Sol / sağ"), ("Up / down", "Yukarı / aşağı"),
    ("Glow with the music", "Ritme göre parlama"),
    ("Metal spheres", "Metal küreler"), ("Spinning ring", "Dönen halka"), ("Ring speed", "Halka hızı"), ("Ring text", "Halka metni"),
    ("Empty: artist and album", "Boş bırakılırsa: sanatçı ve albüm"),
    ("Player panel", "Oynatıcı paneli"), ("Show", "Göster"), ("Opacity", "Opaklık"),
    ("Drag the panel on the desktop to move it.", "Taşımak için paneli masaüstünde sürükleyin."),
    ("Clock", "Saat"), ("Corner", "Köşe"),
    ("Bottom right", "Sağ alt"), ("Bottom left", "Sol alt"), ("Top right", "Sağ üst"), ("Top left", "Sol üst"), ("Hidden", "Gizli"),
    ("Restore defaults", "Varsayılanları geri yükle"),
    ("Keeps your background and your picture.", "Duvar kağıdınız ve resminiz olduğu gibi kalır."),
];

#[cfg(test)]
mod tests {
    use super::TR;

    /// The source has every text as "English", "Portuguese": right after a bracket, or at the end of the line in items(). A text that comes with a merge fails here.
    #[test]
    fn every_text_has_turkish() {
        let texts = regex_lite::Regex::new(r#"\("([^"]+)", "|, "([^"]+)", "[^"]*"\),\r?\n"#).unwrap();
        let files = [include_str!("main.rs"), include_str!("app.rs"), include_str!("backdrop.rs"), include_str!("customize.rs"), include_str!("scene.rs"), include_str!("widget.rs")];
        let all: Vec<&str> = files.iter().flat_map(|f| texts.captures_iter(f)).map(|c| c.get(1).or(c.get(2)).unwrap().as_str()).collect();
        let missing: Vec<_> = all.iter().filter(|en| !TR.iter().any(|p| p.0 == **en)).collect();
        assert!(missing.is_empty(), "{missing:?}");
        assert!(TR.iter().all(|p| all.contains(&p.0)), "a text nobody shows: {:?}", TR.iter().filter(|p| !all.contains(&p.0)).collect::<Vec<_>>());
    }

    #[test]
    fn language() {
        for (file, windows, want) in [("tr", 0x409, "tr"), ("TR_tr", 0x409, "tr"), ("en", 0x41F, "en"), ("", 0x41F, "tr"), ("", 0x416, "pt"), ("", 0x409, "en")] { assert_eq!(crate::lang(file, windows), want, "{file} {windows:x}") }
    }

    #[test]
    fn percent() {
        for (text, v, want) in [("%{}", 50.0, "%50"), ("%{}", -12.0, "-%12"), ("{}%", -12.0, "-12%")] { assert_eq!(crate::signed(text, v), want) }
    }

    /// The mod file is there three times: in the store, for install.ps1 and in Turkish. All start the same programs.
    #[test]
    fn mod_files_agree() {
        let runs = |s: &str| s.lines().filter_map(|l| l.split_once(" = ")).map(|l| l.1.to_string()).collect::<Vec<_>>();
        let store = runs(include_str!("../../../mods/view-bar-spotify.txt"));
        assert_eq!(store.len(), 5);
        assert_eq!(store, runs(include_str!("../view-bar-spotify.txt")));
        assert_eq!(store, runs(include_str!("../view-bar-spotify.tr.txt")));
    }
}
