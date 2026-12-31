# Themes

Themes live in [`packages/addons/themes`](../packages/addons/themes/), one TOML file per theme, next to the icon, emoji and font packs. The marketplace lists each one in [`packages/catalog/index.toml`](../packages/catalog/index.toml) under `[[themes]]` with `base = "themes/<id>.toml"`; the site publishes the files under `catalog/themes/`.

## Editing on the device

Design → Themes → Customize theme edits the tint colour and strength, corner roundness, text size and the chat background (image, Lottie animation, opacity) on the phone. The first edit of a theme from the marketplace copies it into a theme of your own (`themes/custom.toml`, then `custom-2.toml` and so on in astral's folder) and applies it; later edits rewrite that file, and the Clear section removes a field from it, so astral falls back to its default. Your themes at the end of that page renames, duplicates, shares and deletes your themes, and switches between them.

Themes made or imported on a phone (`custom`, `custom-*`, `css-*` and `unbound-*`) travel whole in backups (`[[own_themes]]`) and in sync, up to 64 KiB each and 256 KiB together. A share link, `astral://theme?data=`, holds the theme's fields as compressed JSON, up to 16 KiB; astral shows every address the theme loads from before adding it. A living background and glass travel with it. Share theme also makes a picture, `astral-theme.png`, that shows the theme and holds the same link, in the file itself and, when the link is short enough, as a QR code. Hold the picture in a chat and choose Add Theme, or import the file.

## Format

A theme (TOML) maps ARGB colours to ARGB colours under `[colors]` (gradient stops included), can replace the stops of Discord's own background gradients, which Nitro app themes draw with, using `[background] gradient = ["#RRGGBB", ...]`, can draw a picture behind the messages of every chat with `[background] image = "https://..."` and `opacity` (0 to 1; Unbound themes' `background.url` and `opacity` import into these), or a looping Lottie animation with `[background] animation = "https://....json"`, which takes the place of `image`, and can scale corner radii (`[radius] scale`) and font sizes and line heights (`[font] scale`). The rewriter applies all of it in place in each batch before Discord's host decodes it, so Discord draws its own views with the theme; astral's own cards are built separately and keep their sizes.

"Import theme" on the Design page (or `astral dev theme import`) converts an Unbound theme's `raw` and `semanticColors` overrides, or a Vencord or BetterDiscord `.css` theme's custom properties, into colour mappings. A CSS theme's `--name` variables are read from every rule, later ones winning; hex, `rgb()`, `hsl()` and `var()` values resolve, and each name maps to the Discord token of the same name (`--background-primary` is `BACKGROUND_PRIMARY`, `--primary-500` the raw `PRIMARY_500`). Its `@name` and `@description` header lines name the theme; a file that only `@import`s remote CSS is refused with a note to import that file instead. Raw names resolve through Discord's raw palette and semantic tokens through Discord's semantic table (see below), using each token's dark-theme raw colour and opacity, which is what Phoenix sends. Overrides apply wherever Phoenix draws with those values; Nitro app themes paint their own gradient backgrounds, which stay.

## Living backgrounds

`[living] scene = "aurora"` (or `waves`, `glow`) draws three soft pictures in the theme's `colors` over the chat's background, inside a box that clips them, and lets Discord's animation engine drift each one there and back for its own time (7 to 18 seconds, divided by `speed`). astral sends one update per turn, not one per frame. Until Discord has sent its first animation, astral moves the pictures itself, at most 20 times a second.

## Shaders

A shader is an addon of its own, picked on Design → Shaders and drawn over whatever theme is on. `packages/addons/shaders/<id>/` holds `manifest.toml` and `shader.wgsl`, a WGSL `paint` function. The manifest can give up to four `colors`, a `speed`, an `opacity` and `wakes_on_messages = true`. Without `colors` it takes the theme's: its `[living] colors`, else its background gradient. It takes the place of the theme's living background, which comes back when the shader is switched off or does not compile.

astral puts `paint` in a whole shader (`crates/shader/src/lib.rs`), checks and translates it with naga. On iPhones it becomes Metal for Discord's own `shader` view, whose entry points are `vs_main` and `fs_main` and whose `uniforms` are an array of numbers that lands in buffer 0. `crates/wire/src/shader.rs` sends new numbers 30 times a second and stops while the phone rests. Loops are bounded and array reads are clamped, because shaders come from strangers. On Android it becomes SPIR-V for Vulkan, or OpenGL ES 3.0 on a phone without a Vulkan 1.1 chip: the wire adds a plain view named `astral-shader`, and `apps/android/native/src/interface/shader_view.rs` lays a texture over it and draws from a thread of its own. In the studio the WGSL stays as it is and the browser's WebGPU draws it on its own clock. The studio first asks the same compiler, built for the browser with `astral site-wasm shader-check`, whether phones can draw it: Metal, OpenGL ES and Vulkan each have to accept it. If one refuses, the editor marks the line, and the shader can't be exported or published.

A shader can read three numbers about the open chat: `chat_liveliness()`, from 0 to 1, falls by half every 30 seconds without a message; `chat_quiet_seconds()` counts from the last message up to 3600; `chat_typing()` is how many people type. `crates/wire/src/chat_pulse.rs` makes them from the times of `MESSAGE_CREATE` and `TYPING_START` alone, and only while a shader reads them. No text and no names reach a shader. With `wakes_on_messages = true` nothing is drawn until a message arrives in the open chat; the shader then moves for three seconds, slower and slower, and stops. A very busy chat gets at most 15 seconds of motion a minute. The studio plays a pretend chat, whose liveliness has a slider.

Living backgrounds and shaders stand still, filling the chat, with Reduce Motion, in Low Power Mode (battery saver) and from the first step of the phone's heat warnings. No turns start while Discord is in the background or 30 seconds after the last touch, and removing the chat ends them. iOS reports power and heat as they change; on Android astral asks every 15 seconds while Discord is open.

## Tokens

`[tokens]` recolours Phoenix's semantic tokens by name instead of by value, so two tokens that share a colour can differ: `BACKGROUND_BASE_LOW = "#1e1b2e"` sets it in every base theme, and `[tokens.TEXT_MUTED] dark = "#a0a0c0"` with `light`, `ash`, `onyx` or `all` sets one base theme or every one. Importing an Unbound theme writes its `semanticColors` here too: the first value for `ash`, `dark` and `onyx`, the second for `light`. Colours are CSS (`#rrggbb`, `#rrggbbaa`, `rgb()`, `hsl()`). astral copies Phoenix's four colour tables once, points Phoenix at the copy and writes the tokens into it, so a theme switch takes effect where Phoenix next reads a colour. Each Discord build is checked against the slot lists in [`palettes/`](themes/palettes/): when no list matches that build's tables, tokens stay off, the log says why, and `[colors]` keeps working. iOS 27 seals the pages holding Phoenix's colour pointers against protection changes and remapping, so on iOS the tables are found and checked but tokens stay off with that reason in the log.

## Elements

`[[elements]]` restyles one element of Discord's layout by its element ID, the `accessibilityId` Phoenix lays it out with. Each rule names an `id` (matched as a prefix, so `message.content:` covers every message; `exact = true`, from astral 0.63, takes only that ID, so `composer` leaves `composer.gift` alone), optionally a `within` ancestor ID and a node `type`, and the style to apply: `background`, `text_color` and `border_color` (hex, like `[colors]`), `border_width` (0 to 8, default 1), `radius` (0 to 64), `opacity` (0 to 1), `text_scale` (0.5 to 3), `padding` and `margin` (one number or four edges), or `hidden = true`. On iPhones with iOS 26 and later, `glass = true` makes the element a pane of Apple's Liquid Glass while glass is on; its `background` then tints the glass, and stays a plain colour everywhere else.

```toml
[[elements]]
id = "chat-input"
background = "#1e1b2e"
radius = 18

[[elements]]
id = "send-button"
within = "chat-input"
border_color = "#c792ea"
```

Rules apply under plugin patches, so a plugin that styles the same element wins. A theme holds up to 64 rules. In the studio's theme builder, **Pick on the phone** and a tap write a rule for you; its Elements tab lists the IDs Discord lays out on each screen, with the IDs around them.

## Liquid Glass

On iOS 26 and later, `[glass]` draws Discord's tab bar, voice controls and sheets with Apple's Liquid Glass. `style` is `regular`, which stays readable over anything, or `clear`, which shows more of what is behind it. `tint` colours the glass (hex, like `[colors]`).

```toml
[glass]
style = "clear"
tint = "#40c792ea"
```

Themes without it follow the **Liquid Glass** switch on the Design page. Older iOS versions, Android and phones with Reduce Transparency on keep Discord's own look. Glass replaces a blur only on a bar low on the screen: headers, whole pages, masked views and anything in a scrolling list keep their blur, so an addon gets a glass bar by giving it Phoenix's `blur` property there.

## Discord's palettes

Phoenix sends colours as ARGB values, so a theme maps the values Discord draws with.

- [`palettes/phoenix-tokens.toml`](themes/palettes/phoenix-tokens.toml): every semantic token Phoenix itself draws with, read from its Rust binaries (`PhoenixFatClient` in the IPA, `libapp.so` in the APK), with its colour in each theme (`ash`, `dark`, `light`, `onyx`). Phoenix keeps one table of RGBA floats per theme in token order; `astral palette phoenix --ipa <Discord.ipa> --apk <arm64 split> --origin <description>` finds those tables, checks the two apps agree, and carries each token's name over from the previous file by matching values, so it keeps working once Discord drops React Native. Tokens Phoenix adds are written as `UNNAMED_<index>` until they are named in the file. The studio edits these tokens.

Two older tables, copied from Discord's React Native source, name the raw colours:

- [`palettes/discord-raw.toml`](themes/palettes/discord-raw.toml): every raw colour by name, such as `NEUTRAL_86 = "#1a1a1e"`.
- [`palettes/discord-semantic.toml`](themes/palettes/discord-semantic.toml): every semantic token with its raw colour and opacity in the `ash`, `dark`, `light` and `onyx` themes. Regenerate it with `astral palette semantic --source <generated-definitions.tsx> --origin <description>`.

astral ships both with the app for the Unbound importer. To recolour a token, look up its raw colour for the theme you target and use that ARGB value as the key. Common tokens:

| Token | Dark | Light |
| --- | --- | --- |
| `BACKGROUND_BASE_LOWEST` | `FF121214` (NEUTRAL_92) | `FFF3F3F4` (NEUTRAL_4) |
| `BACKGROUND_BASE_LOWER` | `FF1A1A1E` (NEUTRAL_86) | `FFFBFBFB` (NEUTRAL_2) |
| `BACKGROUND_BASE_LOW` | `FF202024` (NEUTRAL_82) | `FFFBFBFB` (NEUTRAL_2) |
| `BACKGROUND_SURFACE_HIGH` | `FF242429` (NEUTRAL_79) | `FFFFFFFF` (NEUTRAL_1) |
| `TEXT_STRONG` | `FFFBFBFB` (NEUTRAL_2) | `FF28282D` (NEUTRAL_76) |
| `TEXT_DEFAULT` | `FFEFEFF1` (NEUTRAL_5) | `FF2E2E34` (NEUTRAL_72) |
| `TEXT_MUTED` | `FF96979E` (NEUTRAL_29) | `FF6C6D76` (NEUTRAL_41) |
| `TEXT_LINK` | `FF4D96EE` (BLUE_NEW_37) | `FF006DD4` (BLUE_NEW_53) |
| `INTERACTIVE_TEXT_DEFAULT` | `FFABACB2` (NEUTRAL_23) | `FF595A63` (NEUTRAL_47) |
| `CONTROL_BRAND_FOREGROUND` | `FF949CF7` (BRAND_360) | `FF5865F2` (BRAND_500) |
| `STATUS_POSITIVE` | `FF23A55A` (GREEN_360) | `FF24934E` (GREEN_400) |
| `BORDER_SUBTLE` | `1F97979F` (OPACITY_12) | `4797979F` (OPACITY_28) |
| `MENTION_BACKGROUND` | `3D5865F2` (OPACITY_BLURPLE_24) | `3D5865F2` (OPACITY_BLURPLE_24) |
