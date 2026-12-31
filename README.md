<div align="center">

<img src="crates/lumify-desktop/assets/lumify-icon.png" alt="Lumify Logo" width="128" height="128" />

# Lumify

**%100 Saf Rust ile geliştirilmiş yeni nesil, yüksek animasyonlu, ultra hafif masaüstü müzik akış ve deneyim uygulaması.**  
*by **Lumi Studio***

[![Version](https://img.shields.io/badge/version-v1.0.0-F06B9B?style=for-the-badge)](https://github.com/KawaiiErdem/lumify/releases/tag/v1.0.0)
[![Language](https://img.shields.io/badge/Rust-100%25_Pure-DEA584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Linux_%7C_Windows-7E57C2?style=for-the-badge)](https://github.com/KawaiiErdem/lumify/releases)
[![License](https://img.shields.io/badge/License-MIT-4ED4B4?style=for-the-badge)](LICENSE)

</div>

---

## Neden Lumify?

Modern masaüstü müzik uygulamalarının neredeyse tamamı ağır Chromium / Electron tabanlıdır; tek bir pencere için 500–900 MB RAM tüketir, 60 FPS sınırında takılır ve neredeyse hiçbir görsel özelleştirme sunmaz.

**Lumify**, sıfırdan **%100 saf Rust** (`iced` + `wgpu` + `rodio` + `rusqlite`) ile inşa edildi:
- **140+ FPS GPU hızlandırmalı arayüz** + **4× MSAA donanımsal kenar yumuşatma**
- **Canlı yük altında 247 MB RAM (Tam Mod)** ve **GPU olmadan 0 VRAM Ultra-Lite Mod**
- **34 MB tek dosya binary** — kurulum şişkinliği yok, tarayıcı motoru yok
- **Spotify, YouTube Music ve SoundCloud** tek çatı altında

---

## Uygulama İçi Görseller

### Tam Ekran Senkron Şarkı Sözleri & Canlı 3-Bant Visualizer (Karanlık & Aydınlık Mod)
| Karanlık Mod (3-Bant Perde + Sekaipop Karaoke) | Aydınlık Mod (Yumuşak Geçişli Kapak & Sözler) |
| :---: | :---: |
| ![Lumify Tam Ekran Karanlık](docs/screenshots/full_06_fullscreen_lyrics_dark.png) | ![Lumify Tam Ekran Aydınlık](docs/screenshots/full_05_fullscreen_lyrics_light.png) |

### Ana Arayüz, Çalma Listeleri & Lumiya
| Çalma Listesi & Sağ Panel Kapak Blur | Lumiya (Optik Arka Plan Bulanıklığı) |
| :---: | :---: |
| ![Lumify Ana Arayüz](docs/screenshots/full_01_playlist_hero_right_bleed.png) | ![Lumify Lumiya](docs/screenshots/full_04_lumiya_blurred_modal.png) |

---

## Lumify v1.0.0 vs Spotify Desktop — Canlı Performans Karşılaştırması

<div align="center">
  <img src="docs/screenshots/benchmark_lumify_vs_spotify.png" alt="Lumify v1.0.0 vs Spotify Benchmark" width="100%" />
</div>

*(Ölçümler Arch Linux / Wayland üzerinde `lumify-desktop v1.0.0` release binary ile 6 canlı sahne geçişi, GPU shader blur, ses motoru, Discord IPC ve çevrimiçi keşfet aktifken alınmıştır.)*

| Özellik / Metrik | **Lumify v1.0.0 (Tam Mod — GPU)** | **Lumify v1.0.0 (Ultra-Lite — CPU)** | **Spotify Desktop (Chromium / CEF)** |
| :--- | :---: | :---: | :---: |
| **Mimari** | %100 Saf Rust (`wgpu` + `rodio`) | %100 Saf Rust (`tiny-skia` CPU) | Chromium / CEF + JS (6–9 işlem) |
| **Disk / Binary Boyutu** | **34 MB** (tek dosya) | **34 MB** (aynı binary) | ~350–500 MB |
| **Başlangıç Anı RAM** | **5.4 MB** | **5.4 MB** | ~250+ MB |
| **Canlı Yükte Ort. RAM (RSS)** | **247.5 MB** | **97.3 MB** | ~450–900 MB |
| **Canlı Kare Hızı (FPS)** | **~141 FPS** (`7.08 ms`) | **~40 FPS** (0 MB VRAM) | 60 FPS (`16.6 ms`) |
| **Kenar Yumuşatma** | Donanımsal **4× MSAA** | Yazılımsal AA | Tarayıcı kompozitörü |
| **Tema Motoru** | Material, Liquid Glass, Manga, Sakura, 20 Palet + Özel Arka Plan | Temiz düz tema | Sabit tek tema |
| **Dinamik Kapak Rengi** | Anlık baskın renk & tam ekran 3-bant visualizer | Destekli | Kısıtlı |
| **Şarkı Sözleri** | Kelime/hece takip + 20+ dil anlık çeviri + slowed/sped-up otomatik senkron | Destekli | Temel satır takibi (çeviri yok) |
| **Discord Rich Presence** | Dahili, sıfır kurulum, canlı şarkı sözü & süre | Dahili, sıfır kurulum | Eklenti / 3. parti araç gerekir |
| **Sistem Medya Kontrolleri** | Evrensel **MPRIS2** (Linux) + fare yan tuşları + Bluetooth kulaklık | Evrensel **MPRIS2** | Destekli |
| **Gerçek Zamanlı 5-Bant EQ + Bass** | Dahili Biquad DSP (10 hazır profil + özel) | Dahili Biquad DSP | Linux masaüstünde yok |
| **Çevrimdışı İndirme** | Tekli parça & tüm çalma listesi toplu indirme | Destekli | Sadece abonelik + şifreli önbellek |
| **Açık Kaynak & Lisans** | **MIT** | **MIT** | Kapalı kaynak |

---

## Öne Çıkan Özellikler

- **Gelişmiş Tema & Blur Stüdyosu**:
  - **Material**, **Liquid Glass** (optik kırılma, kenar parıltısı, fare ışığı), **Manga Kağıdı** ve **Sakura** (dökülen çiçek yaprakları) temaları.
  - **20 hazır renk paleti** (Lumi'nin ana rengi **Sakura** ile başlar), **Dinamik Şarkı Rengi** modu, özel arka plan görseli, bulanıklık ve karanlık ayarı.
- **Sekaipop Kalitesinde Şarkı Sözleri & Tam Ekran Modu**:
  - Kelime ve hece vurgulu akıcı karaoke motoru, sürekli yumuşak blur/renk geçişi, **slowed / sped-up** parçalar için otomatik süre oranlı senkron ölçekleme.
  - **Anlık çeviri**, ayrı şarkı sözü yazı tipi seçimi ve 4 aşamalı sinematik GPU blur geçişi.
  - Gerçek zamanlı 3-bant PCM analizli tam ekran görselleştirici (`3-Bant Perde`, `Spektrum`, `Aurora Dalga`, `Sakin`).
- **Akıllı Oynatma & Kalıcı Oturum**:
  - Kapatıp açtığında son kaldığın **çalma listesi**, **parça**, **tam saniye**, **karıştırma** ve **tekrar** modlarıyla kaldığın yerden devam eder.
  - Bağlama duyarlı akıllı tekrar/karıştırma, gerçek geçmiş bazlı *Önceki Şarkı*, **AI Smart Mix**, ve **sıvı fizikli yüklenme Play/Pause butonu**.
- **Spotify, YouTube Music & SoundCloud Entegrasyonu**:
  - Spotify PKCE OAuth girişi, tek tıkla Spotify çalma listesi aktarımı, otomatik yüksek çözünürlüklü kapak tamamlama.
- **Discord Rich Presence & Evrensel Medya Kontrolleri**:
  - Sıfır kurulumla yerel Discord IPC bağlantısı — çalan şarkıyı, canlı şarkı sözünü ve süreyi gösterir (çalma listesi adını gizli tutar).
  - Linux **MPRIS2** (`org.mpris.MediaPlayer2.lumify`) ile masaüstü müzik widget'ları, klavye medya tuşları, Bluetooth kulaklıklar ve fare yan tuşlarıyla tam uyum.
- **20+ Dil Desteği** & **Uygulama İçi Güncelleme Bildirimi** (sol menü çubuğunda otomatik güncelleme rozeti).

---

## Mimari (9 Saf Rust Crate)

```text
lumify/
├── crates/
│   ├── lumify-core       # SQLite kalıcı depolama, ayarlar, çalma listeleri & modeller
│   ├── lumify-audio      # Rodio ses motoru, 5-bant biquad EQ DSP & gerçek 3-bant PCM analiz
│   ├── lumify-theme      # 20 palet, dinamik renk üretimi, yay fiziği (Spring) & tema şemaları
│   ├── lumify-lyrics     # LRCLIB sıkı eşleştirici, slowed/sped-up oto-senkron & çeviri
│   ├── lumify-providers  # Spotify PKCE OAuth, YouTube Music, SoundCloud & yt-dlp önbellek
│   ├── lumify-discord    # Sıfır bağımlılıklı çoklu soket Discord Rich Presence IPC
│   ├── lumify-i18n       # 20+ dil (Türkçe tam karakter desteği dahil)
│   ├── lumify-updater    # GitHub Releases sürüm denetleyici
│   └── lumify-desktop    # Iced + WGPU masaüstü arayüz, özel WGSL shaderlar & MPRIS2
└── .github/workflows/
    └── release.yml       # Linux & Windows (Lumify.exe) otomatik CI/CD Release
```

---

## Kurulum & Çalıştırma

### Hazır Sürümler (Linux & Windows)
[Releases](https://github.com/KawaiiErdem/lumify/releases) sayfasından işletim sistemine uygun arşivi indir:
- **Linux (`x86_64`)**: `lumify-linux-x86_64.tar.gz` → `./lumify` (Ultra-Lite için `./lumify --lite`)
- **Windows (`x86_64`)**: `lumify-windows-x86_64.zip` → `Lumify.exe`

### Kaynaktan Derleme
```bash
git clone https://github.com/KawaiiErdem/lumify.git
cd lumify
cargo build --release -p lumify-desktop
./target/release/lumify-desktop
```

---

<div align="center">
  <sub>Made with Rust & Sakura by <b>Lumi Studio</b> • MIT License</sub>
</div>
