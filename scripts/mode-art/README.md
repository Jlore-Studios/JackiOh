# The modes' art

The fourteen scenes of `apps/web/src/modes/art/` (R10049000), one a way to play: the game's own cards, as they look in the
client, staged as physical ones around the mode's prop. Nothing in CI runs this folder; run it to change a scene.

1. `node scripts/mode-art/faces.mjs "<card id>|<card name>" …` photographs each card face a scene names (the constants
   at the top of `scenes.py`) and the card back from a running dev client into `faces/`.
2. `python scenes.py draft <scene> …` renders 480x360 drafts into `out/`, in a few seconds each; a number in place of
   `draft` renders 1200x900 at that many samples (the shipped ones are 96, two to three minutes each on four cores).
   It needs Python 3.13 with `bpy` (Blender as a module), `numpy` and `pillow`.
3. `python grade.py` gives each render its finish and writes the WebP the client ships, 30 to 100 KB each.

`kit.py` holds what the scenes share: the card, the materials, the lights and the camera. A scene is one function of
`scenes.py` named for its mode's `PlayCardId` (`random_` is `random`'s, a Python module's name).
