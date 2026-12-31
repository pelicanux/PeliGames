# Native modifier-key events

The optional `modifier-key-events` feature forwards physical modifier key press and
release events on X11 and Wayland. Their XKB names are delivered in
`Keystroke.key`, with `key_char: None`. This lets shortcut recorders distinguish
left and right Ctrl, Alt, Shift and Super. Without this feature, upstream behavior
is preserved. This copy is based on GPUI 0.2.2; the original Apache-2.0 license
and notices are retained. The changes are confined to the Linux input adapters
and the opt-in Cargo feature.

## Backdrop diffusion on Linux/Blade

`Styled::backdrop_blur(Pixels)` filters previously drawn content without filtering
foreground text or children. `backdrop_saturation(f32)` controls only the filtered
backdrop. The Linux/Blade path uses a region-limited, half-resolution separable
Gaussian, persistent scratch textures, rounded clipping and a composition barrier.
Frames without a backdrop retain the original direct rendering path. Other
platform renderers do not emit this effect.
Composition barriers preserve bounds-tree ordering within each subsequent epoch,
so overlapping foreground labels remain above image-backed panel materials.

The sidebar enables diffusion only while the rail is expanded, and honors the
interface glass setting, opaque surfaces and performance mode.

GPU pixel/resize checks and a bounded rendering measurement are in
`src/platform/blade/backdrop_tests.rs`; scene ordering/replay is checked in
`src/scene.rs`. The original Apache-2.0 license remains in force.

## Sized full-color SVGs

`SvgSize` is re-exported so clients can use the existing public
`SvgRenderer::render_pixmap` with explicit device dimensions, rather than always
rasterizing intrinsic SVG dimensions. The monochrome SVG path is unchanged.

## Rounded image viewport

`Window::paint_image_in_rounded_viewport` separates the image plane from its
rounded viewport. Cover/zoom images can extend beyond a panel while preserving
both aspect ratio and antialiased panel corners. Existing `paint_image` calls
retain their previous behavior. Sprite layout and clipping agree across Blade,
Metal and DirectX; the Vulkan pixel regression is in
`src/platform/blade/rounded_image_tests.rs`.

## Images at fractional positions

`paint_image` and its variants move the image plane to whole device pixels, which
keeps still and scrolled images sharp but makes a slow movement advance in steps.
They never move the rounded viewport. `Window::paint_image_unsnapped` leaves the
plane where it is given as well, with linear filtering. The other functions,
shaders, sampler and sprite layout are unchanged. The edge is
antialiased only where the plane covers it, so an opaque image needs a plane half
a device pixel larger than its viewport on every side. The pixel regression is
also in `src/platform/blade/rounded_image_tests.rs`.

## Test selector bounds

With `test-support`, frame reset clears selector bounds together with the scene.
`VisualTestContext::debug_bounds` therefore describes the current frame and does
not return stale bounds for elements removed in earlier frames. This change is
compiled out of normal application builds.

## Atlas image edge isolation

Full-color image sampling is clamped to the tile's first and last texel centers
on Blade, Metal and DirectX. Linear filtering cannot blend neighbouring atlas
allocations into expanded images or translucent shading masks.

## Atomic backdrop shade composition

`Window::paint_shaded_image_in_rounded_viewport` applies the details veil in the
image shader before element opacity and rounded coverage. The banner and veil
share one draw primitive and one antialiased edge. Existing image APIs retain
unshaded rendering. The sprite alignment word carries the shade mode without
changing the binary layout; Blade, DirectX and Metal use the same gradient stops.

## Initial folder of the path picker

`App::prompt_for_paths_in` opens the same picker as `prompt_for_paths` starting in
the given folder. Only the Linux portal uses it; other platforms ignore the
folder. `prompt_for_paths` and its options are unchanged.

## Rounded clipping of children

`overflow_hidden` clips children to a rectangle, so a square child that reaches a
rounded corner paints outside the arc. `Styled::clip_corners()` also cuts the
children of a `div` at its corner radii, inside its border, as `overflow: hidden`
with `border-radius` does in CSS. The `div`'s own background, border and shadow are
unaffected, and nothing changes for elements that do not call it.

Quads, shadows, underlines, glyphs, images, paths and backdrops all follow the
clip, with antialiased edges. When clipping elements are nested, the innermost one
wins; keep the inner element inside the outer arc. Elements drawn with `deferred`
are not clipped by the ancestors they are declared in. Use it on window roots and
on dialogs whose header or footer touches the edge.

`Styled::fade_edges(horizontal, vertical)` uses the same clip to make the children
transparent at the edges of the `div` and solid only at those distances from them.
The background and the border of the `div` itself do not fade. Backdrops ignore it.

Blade implements and tests the clip. Metal and DirectX carry the same fields and
shader code, but the Linux build does not compile them.

The Vulkan pixel regression is in `src/platform/blade/corner_clip_tests.rs`. With
`test-support`, `VisualTestContext::painted_at` names the primitives that cover a
point after every clip, without a GPU.

## Typeface override

`TextSystem::set_typeface_override` receives a rule that can replace the font and
the size of any text, given the ones an element asks for. A theme can change the
lettering of the whole application without every element knowing about it. A line
with several runs uses the largest size they get. Refresh the windows after
changing the rule.

## Glyph masks

`WindowTextSystem::glyph_mask` rasterizes one character, with font fallback, and
returns its coverage and its offset from the pen position. Effects that compose
their own images can use the fonts of the application without another rasterizer.
`WindowTextSystem::line_mask` does the same with a whole line, larger than its layout if
asked, and `WindowTextSystem::new` is public so that it can be used away from a window.

## Image updates without a new frame layout

`Window::update_image` replaces the pixels of an image that is already in the atlas
and presents the current scene again. Nothing is laid out or painted, so an
animated background costs one upload and one draw. It returns `false` when the
image is not in the atlas or has another size; paint a new `RenderImage` then.
Blade implements it. Other renderers return `false`.

## Window capture

`Window::capture` draws the last scene offscreen and reads it back as a
`RenderImage`, for transitions between two states of the interface. It waits for
the GPU, so use it once per transition and not in animations. It returns `None`
when the platform does not support it, as in tests.

With `test-support` on Linux, `TestAppContext::rendering` opens windows with real
text and an offscreen Blade renderer, so `Window::capture` also works in tests that
have a GPU and no display server. Other test contexts keep the text and the atlas
that draw nothing. `BladeRenderer` holds an optional surface for this; windows on
the screen always have one.

## Clipboard set by a mouse click on Wayland

`write_to_clipboard` and `write_to_primary` name the last key or mouse button the
user pressed (`SerialTracker::latest_press`), not only the last key. A copy button
clicked with the mouse used the serial of an old key press, or zero, and a
compositor that compares it with the current selection ignored the copy.

## Events sent by the application

`DispatchEventResult` is public, as the public `Window::dispatch_event` returns it.
Without that, an application cannot send mouse events to its own window, which is how
a game controller moves a pointer over the interface.

## Limit for the corners

`App::set_corner_limit` makes the corners of every element in all windows at most as
round as the given size, for a theme with square shapes. It applies to the background,
border, shadow, blur, clip and images of an element. What is painted directly on the
window, as in a `canvas`, keeps its own corners unless it asks `Window::limit_corner`.
`Styled::keep_corners` leaves an element out of the limit.

## Ellipsis for the final width of a text

A text with `truncate` was cut for the first width it was measured with, which may be
none at all or almost zero. It is now cut again in `prepaint` for the width it got.
Measuring, and so the size of the elements, stays as it was.

## Image dropped before it is drawn

`BladeAtlas::remove` forgets the uploads that wait for a texture it destroys. An image that
was painted and dropped before the next frame reached the GPU made that frame panic.

## Parent of a file dialog

The window stays exported as the parent of a file dialog for a moment after the answer. It was
dropped with the answer, sometimes before the dialog closed, and KWin then left the window as
dark as it makes the parent of a modal dialog.

## Emojis with a font of the application on Linux

The text system draws color fonts in the COLRv0, CBDT and sbix formats. A system
whose emoji font is COLRv1 only has blank emojis. When the application loads the
"Twemoji Mozilla" font, `src/platform/linux/emoji.rs` finds the emojis of each line
and shapes them with it, whatever the font of the text is. Without that font, the
fallback of the system is used as before.

The paths of `ExternalPaths` are public, for the tests of the application to drop files.

## Slow frames for motions without end

`Window::request_slow_frame` draws the current view again about 30 times per second
(`SLOW_FRAME`) instead of at every frame of the screen. All the motions of a window share
one timer, and nothing is asked while the given bounds are out of sight or the window is
not active. `Window::request_frame_after` does the same after a given time.
`Window::keep_moving_while_inactive` is for a window that is followed from another one.

An `Animation` with `repeat()` uses it. An element that moves out of what clips it would
stop there, so such an animation belongs to a parent that stays in place. `img` uses it for
animated images, at the time of their next frame, and skips the frames that are shorter than
the time between two drawings. After it was out of sight, an image goes on from the same frame.

## No presentation without a change after input

GPUI presents the same scene again at every frame of the screen for one second after any
input, for macOS displays not to lower their refresh rate. Only macOS does it now: on Linux,
moving the mouse over the window sent the whole scene to the GPU at the rate of the screen.
