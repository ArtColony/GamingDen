# PSAvatar illustration API · core 1

Use PSCat from the package root. The adjacent README gives your exact actor ID. Run the fixed loader once, then enter `Avatar begin` for these calls. Names such as `/companion` are literal PostScript names. A standalone page supplies PageSize and showpage. Import only reviewed packages. Treat query results as read-only.

## Stack reference

Inputs are shown in push order. A viewport is `x y width height`, measured from its lower left in the caller's current user space. A direction is a dictionary such as `<< /expression /dry /view 1 >>`.

| Inputs and procedure | Result |
|---|---|
| `/actor describe` | Dictionary with /controls (ranges), /views, /bounds, /anchors (names), /preferred, /styles (supported keys) and /expressions (targets). |
| `/actor /style resolveStyle` | Loaded, compatible style name. /auto, missing and incompatible requests select the preferred style. |
| `/actor direction pose` | A new dictionary of normalized channels, including /transparent. Input stays unchanged. |
| `viewport /actor /style direction draw` | No return value. Draws the clipped portrait and restores graphics state. |
| `viewport /actor /style direction anchors` | Dictionary of [x y] points in caller space. Does no painting. |
| `/actor fromDirection toDirection amount mixPose` | New normalized dictionary. Interpolates shared numeric channels, clamping amount to [0,1]. View, transparency and one-sided brow keys switch at .5. |
| `viewport /actor /style direction [pageX pageY] lookAt` | New normalized direction with gx and gy aimed at the target. |
| `viewport /actor /style direction /frame [localX localY] attachment` | One [x y] point in caller space. Use /torso, /head or /face. |

An unknown actor fails lookup. Run a second package's load.ps from a shared compatible root for multi-actor pages. Do not replace an existing ID or shared module with a different definition. Use small local dictionaries for page variables and pair every begin with end.

## Direction

Numeric channels default to zero and clamp to their ranges. Set /transparent to true to omit the stage. Use the CLI option --transparent as well for a PNG with alpha.

| Keys | Range | Positive values |
|---|---|---|
| view | 0 or 1 | Right three-quarter instead of front |
| gx, gy | −1…1 | Aim right and up |
| tilt, turn | −1…1 | Counterclockwise neck roll (up to 11°), extra yaw |
| brow, asym, lid | −1…1 | Raised brows, right bias, wider eyes |
| leftBrow, rightBrow | −1…1 | Override the viewer's left or right raise, otherwise brow ∓ asym |
| smile, breath, lift | −1…1 | Raised mouth corners, breathing and shoulder lift |
| jaw, roundness, blink | 0…1 | Open mouth, narrow lips, close eyes |
| tongue | 0…1 | Optional extension on supported rigs with an open jaw |

Choose /neutral, /happy, /sad, /angry, /fearful, /surprised, /disgusted, /skeptical or /dry for /expression. Missing or unknown labels use neutral. The target vector is [smile brow asym lid jaw]. /intensity defaults to 1 and clamps to [0,1]. Scale the vector by intensity, derive tilt as .23 × asym and set roundness to .85 for jaw above .7. Explicit channels then win individually. Overriding jaw leaves the derived roundness alone. Unsupported keys are ignored. Use numeric values except for the expression name and transparency boolean. Static direction has no idle motion or voice.

## Coordinates and attachment

Use positive width and height. Design units have y up, origin at viewport center, scale height / 320. Bounds [-160 -160 160 160] describe the square framing area including margins. Narrow crops can trim ears. Stage coverage is up to 2.5 times the height. The neck rests at [0 -72]. Neck and prop follow breathing and lift. The two eye sockets and gaze midpoint follow the head and face transforms before pupil motion. Reuse identical operands for draw and anchors.

Inside Avatar, define /actorID to be the ID from example.ps and try

```postscript
/direction << /view 1 /expression /skeptical /intensity .4 /gx -.65 >> def
0 0 400 400 actorID /auto direction draw
0 0 400 400 actorID /auto direction anchors /prop get aload pop
gsave translate gold 0 -12 M 0 -25 L 2 S 0 -31 7 gem grestore
```

Use /leftEye, /rightEye, /gaze, /neck or /prop as the key. The model owns the attachment point. The page owns the attached object.

## Blend, aim and attach

Use the same placement for the gaze query and draw. Inside Avatar with actorID defined, try

```postscript
/placement {0 0 400 400 actorID /auto} def
/mid actorID << /expression /dry >> << /expression /surprised >> .6 mixPose def
/aimed placement mid [360 300] lookAt def
placement aimed draw
gold 360 300 8 gem
placement aimed /head [-74 67] attachment aload pop
gsave translate gold 0 0 6 gem grestore
```

lookAt measures from the eye midpoint in the transformed face frame. Strength reaches one at 64 design units. A coincident target returns zero gaze. Each rig interprets gx and gy in its own way. attachment returns a position, leaving scale and rotation of the accessory to the page. The torso frame follows breathing and lift, head adds roll and stretch, and face includes the rig's faceFrame.

## Model and style extension

Register a model under `actors /id << ... >> put`. Its /preferred and /compatible select styles. Set /bg, /halo and /trim to packed RGB integers for the default stage. /sep is half the resting eye separation. /eyeY, /mouthY and /prop are design coordinates. Implement /torso and /head with no stack arguments. Paint the skull first, apply /faceFrame for shared facial transforms, then invoke pair and lips in occlusion order. Keep /faceFrame consistent with anchors. The eye procedure receives local coordinates and can read side (−1 or 1), raise and openEye. Use `/eye /brightEye load` for the shared eye.

A style is looked up above the model. It can replace /eye, /head, /stage or /paint. The model sets the fill color and constructs the current path before paint. Consume that path. Use gsave around fill to preserve it for outlining. /elastic controls jaw stretch, /eyeRatio affects brightEye, and /hatch enables engrave where called. To try a local treatment in a page after defining actorID use

```postscript
styles /etching << /paint /etch load /elastic .09 /eyeRatio .8 /hatch true >> put
actors actorID get /compatible get /etching true put
0 0 400 400 actorID /etching << /expression /happy >> draw
```

| Drawing helpers | Effect |
|---|---|
| `x y M`, `x y L`, `x1 y1 x2 y2 x3 y3 C` | Move, line and cubic curve |
| `F`, `width S`, `solid`, `etch` | Close and fill, stroke, solid fill, or ink outline over fill |
| `16#RRGGBB rgb`, `ink`, `milk`, `gold` | Select a color |
| `x y radius disk`, `x y rx ry oval`, `x y size gem` | Filled marks |
| `{ ... } both` | Execute in mirrored and normal coordinates with side set |
| `side eyeX`, `pair`, `brightEye`, `lips`, `engrave` | Model-context helpers for eye position, paired eyes, single eye, mouth and hatching |

A reviewed package also declares its styles and dependencies in avatar.json and load.ps. Keep the model last in the loader. Confirm compatibility before depending on a treatment. A fallback can render successfully while hiding a misspelled style.
