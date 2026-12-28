// name: Modum
// author: github-kullanici-adiniz
// description: ne yaptığı, kısa tek satır
// permissions: clipboard
//
// Ekleyebileceğiniz izinler: clipboard, windows, system, keyboard, net:api.example.com
// Belgeler: https://github.com/HuhDept/WinRust/blob/main/mods/README.md
// Dosyayı kaydedip arama kartını açın (Alt+Space): mod yeniden yüklenir. print(...) çıktısı modun günlüğüne yazılır.

hotkey "Win+Shift+D" {
    copy(now())
    say(`Kopyalandı: ${now()}`)
}

command "Modumdan merhaba" {
    say("Çalışıyor!")
}

// every 30.min {
//     say("Esneme zamanı")
// }

// at "09:00" { open("https://calendar.google.com") }

// widget "Saat" 1.min { time() }

// search q {
//     if q.starts_with("selam ") { [`Selam, ${q.sub_string(6)}!`] }
// }

// on window_opened(w) {          // gereken izin: windows
//     if w.app == "Telegram" { w.snap("right") }
// }

// expand ";mail" { "ben@example.com" }   // gereken izin: keyboard
