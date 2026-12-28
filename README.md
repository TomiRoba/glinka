<p align="center"><img src="docs/icon.webp" width="120" alt=""></p>
<h1 align="center">Glinka · Глинка</h1>
<p align="center">A quiet game about clay, for Android and Windows. Free, open source, no ads, works offline.</p>
<p align="center"><img src="docs/screens.webp" alt="Main screen, an order, the potter's wheel, the kiln, painting and the auction"></p>

You are a sculptor who moved into an old bathhouse. Customers come with little stories and a vase in mind. Make it from a lump of clay: pull it on the wheel, bake it until it is golden like a cookie, then glaze, pattern and paint it. Buy new colours, patterns, glazes and handles with what you earn. No orders? Make whatever you like and sell it at the auction.

* Any shape: free profile, height, up to 12 sides, facets, twist, dents by hand, 7 kinds of handles, reliefs, feet and rims
* 28 colours in every tone, colour fades, 18 patterns, 7 glazes, and a brush
* Customers never ask for something you do not own
* A light theme by day and a dark one by night, with lamps, and an icon for each
* 10 languages: English, Русский, Українська, 한국어, 日本語, 中文, Deutsch, Français, Español, Português
* Music and all sounds are synthesised while you play
* Updates itself from the releases of this repository, checked by SHA-256

**[Download](https://github.com/TomiRoba/glinka/releases/latest)**

## По-русски

Ты скульптор, и твоя мастерская — старая купальня. Заказчики приносят истории и просят вазы: слепи нужную форму на круге, обожги до золотистого цвета, как печенье, покрой глазурью, нанеси узоры или распиши кистью. На заработанное покупай новые цвета, узоры, глазури и детали. Нет заказов — лепи что хочется и продавай на аукционе.

## How it is made

Rust and OpenGL ES 2.0, without an engine. The whole Android package is about 6 MB.

| | |
|---|---|
| `core` | the game: clay, painting, orders, interface, sound, drawing |
| `desktop` | window, sound output, saving and updates on computers |
| `android` | a thin Java shell and the JNI bindings |
| `tools/bake` | path tracer which computes the light of the hall, once by day, by night and from the kiln |

The light is baked, so it costs next to nothing on a phone; on slow ones the game turns reflections off and lowers the resolution by itself.

```sh
cargo run --release -p glinka          # play on a computer
cargo test -p glinka-core
python tools/build_apk.py              # Android package with a debug key; needs a JDK, SDK 36 and an NDK
```

`desktop/src/main.rs` lists the options for screenshots. After a change of the hall run `cargo run --release -p bake` and `python tools/pack_light.py`.

Releases are built by [release.yml](.github/workflows/release.yml) when a tag like `v0.1.0` is pushed.

## Licence

The code is [MIT](LICENSE). The fonts (Nunito, Jua, M PLUS Rounded 1c, Noto Sans SC, reduced to the needed letters) are under the SIL Open Font License, see `core/assets/fonts`.
