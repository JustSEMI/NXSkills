# NXSkills

[English](README.md) | Bahasa Indonesia

Plugin pohon skill survival untuk Pumpkin `0.3.0+`, dibuat oleh **JustSEMI**. Wajib menggunakan **`NXCore`**.

- Versi: `v0.5.1` (build `10`) | Lisensi: MIT | Target: `wasm32-wasip3`
- Izin: `nxskills:use` (default allow), `nxskills:admin` (OP level 2)
- Fitur: 8 cabang x 10 node (total 80 node, 1 halaman per cabang, maks 800 poin), progress bar di atas hotbar, Vein Miner dan Tree Feller saat jongkok (batas peluang default 50%), Lifesteal, leaderboard, serta proteksi anti-exploit.

## Perintah

Alias: `/nxskills`, `/sk`, `/skills`, `/skill`, `/skilltree`

- `/nxskills [cabang]`: membuka hub cabang atau langsung ke cabang tertentu (nama EN/ID)
- `/nxskills bar`: menyalakan atau mematikan progress bar di atas hotbar
- `/nxskills vein` / `/nxskills feller`: menyalakan atau mematikan Vein Miner atau Tree Feller
- `/nxskills top`: menampilkan 10 pemain teratas
- `/nxskills info`: menampilkan progres level dan bonus aktif
- `/nxskills reset [cabang|all]`: mengembalikan poin skill (mengikuti cooldown reset)
- `/nxskills version` (`/nxskills ver`) / `/nxskills help`: menampilkan versi atau bantuan
- `/nxskills admin grant <player> <1-50>`: menambah poin bonus (OP atau konsol)
- `/nxskills admin addxp <player> <1-50000> [cabang]`: menambah XP (OP atau konsol)
- `/nxskills admin reset <player>` / `/nxskills admin reload`: reset pemain atau muat ulang config

## Config

Dibuat otomatis di `plugins/data/nxskills/config.toml` (`config_version = 3`). Bahasa default adalah `lang = "en"` (ubah ke `"id"` untuk Bahasa Indonesia). Pengali XP, XP dasar tiap aksi, batas peluang Vein Miner/Tree Feller, mode Creative, dan notifikasi naik level bisa diatur lalu dimuat ulang dengan `/sk admin reload`.

## Instalasi

```sh
cargo build --release
```

Salin `nxskills.wasm` dan `nxcore.wasm` ke `<server>/plugins/`, lalu restart Pumpkin. Data pemain lama dari `skillstree` dimigrasi otomatis saat dibaca.

## Kontribusi

Kontribusi, laporan bug, dan fork sangat terbuka. Silakan buka issue atau pull request jika ingin memperbaiki atau mengembangkan plugin ini.
