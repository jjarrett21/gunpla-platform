# Can Bandai illustrations drive a 3D assembly viewer?

**Recommendation — hero-view only.** The cleaned finished-kit illustration produced a recognizable model near the source angle. Keep that option for an approximate, curated product preview. Drop generated geometry from the proposed assembly viewer. For the beam tomahawk, the manual shows which two parts to use and the projected direction of motion. The tested meshes could dramatize that motion, but could not reliably show where the parts seat or how their mating faces fit.

Tested on **kit 5545, MG 1/100 Blaze Zaku Phantom (Heine Westenfluss Custom)**, on an Apple M5 Pro with 48 GiB of unified memory. Inference and rendering ran locally. The experiment used public downloads and incurred $0 in service charges.

## Inputs and method

- Bandai’s [10-page PDF](https://manual.bandai-hobby.net/pdf/5545.pdf) downloaded directly. `pdfimages -list` showed one 2,871 × 2,025 JPEG per page. There was no exposed CAD, vector path, or individually selectable part in this PDF to reuse.
- The requested [box-art JPEG](https://bandai-hobby.net/images/2815193.jpg) and the `www` variant served Bandai’s HTML 404 page with an HTTP 200 status. I substituted the color cover illustration from PDF page 1. This is the same kit’s official packaging-style art, and the exact JPEG remains untested.
- I cropped the complete grayscale kit from PDF page 3 (printed page 4), and the beam tomahawk panel from PDF page 8 (printed page 14). The front, rear and side marking drawings on PDF page 1 were held out for a visual cross-check of shared features. Those drawings omit the shoulder shields and Blaze Wizard in the main body views, so I only compared common body details.
- I used [TripoSR upstream revision `107cefd`](https://github.com/VAST-AI-Research/TripoSR/tree/107cefdc244c39106fa830359024f6a2f1c78871) and [Stability AI’s public weights](https://huggingface.co/stabilityai/TripoSR). Python 3.11, PyTorch 2.7.1 on MPS, CPU PyMCubes for the isosurface at a 256³ grid, and vertex colors exported to GLB. The diagnostic views below were rasterized from the exported meshes. The same model and extraction settings were used across the trials.

## Full-kit reconstruction

![Model inputs and three rendered GLB angles for the cover art and cleaned manual image](screenshots/hero-meshes.png)

| Input | What the mesh preserved | What broke |
| --- | --- | --- |
| PDF cover illustration, automatic U²-Net cutout | Orange armor and the lunging pose read near the input angle. | The cutout removed part of the near shield and let effects bleed through. The far shield floats, and a patch of background became solid geometry beneath the tucked leg. The side and rear are lumpy. 101,352 triangles in 32 components. |
| Grayscale finished kit, automatic U²-Net cutout | One lower leg dominated the cutout and the mesh. | Most of the kit disappeared before inference. 10,228 triangles in one component. |
| Same grayscale crop, manually cleaned | Head, stance, both shields and the tall Blaze Wizard pods are recognizable. This was the strongest hero-view candidate. | Details merge into the torso, and the side and rear surfaces are soft. The marking guide shows defined rectangular recessed panels on the backs of the lower legs. Those regions become irregular hollows and ridges on the generated rear. The output has 114,440 triangles in 23 components, fails the watertightness check, and carries no part IDs or assembly state. |

The successful grayscale retry used hand-marked leader lines and text regions, local inpainting, and thresholding to isolate the kit before padding the cutout onto gray. The inpainting left small chips in the silhouette and some visible fill marks. The automatic run shows how sensitive this was to preprocessing.

![Original manual crop, leg-only automatic cutout, and the resulting exported mesh](screenshots/masking-failure.png)

## Step 10: Beam tomahawk

The panel calls for **E1-7** to move toward **E1-8**. I tested whether two separately identifiable pieces could reproduce their visible features, the arrow’s direction, and the fit at the end of the motion.

**TripoSR on individual part crops.** E1-8 retained the profile and open handle. The meshes are thin in side view, with rounded, ambiguous mating details. A fragment of the dashed arrow attached to the E1-7 crop became a false protrusion. Trimming that fragment largely removed the protrusion on rerun, but the cleaned mesh still lacked a dependable locating feature or mating surface. Independent normalization also yielded no common physical scale or coordinate frame.

![E1-7 with the arrow artefact before and after cleanup, and E1-8 from three mesh angles](screenshots/step-neural.png)

**Silhouette extrusion and authored motion.** I cropped the two parts, trimmed the arrow on E1-7, thresholded the crops, and polygonized their outlines. I extruded each profile by 12 crop pixels along the view normal and kept the visible opening in E1-8’s handle. Both proxies are watertight, with 216 and 392 triangles respectively. I kept the source-page positions, then moved orange E1-7 along an authored translation of 107 px right, 51 px down and 12 px in depth, with E1-8 fixed. Thirteen exported GLB frames retain the two separate scene nodes.

![Bandai's step 10 panel and rendered start, midpoint and end poses from the page view and an oblique angle, with an edge-on end view](screenshots/step-motion.png)

| Builder question | Verdict |
| --- | --- |
| Which parts do I pick? | **Partial.** The retained manual labels identify the runner parts. The geometry preserves broad outlines and the E1-8 handle opening. Fine identifying geometry is unreliable. |
| Which way does E1-7 move? | **Pass from the page angle.** The proxy follows the arrow in projection. Out-of-plane depth and final placement were authored. |
| Where does it seat, and can I confirm the orientation from an orbit view? | **Fail.** At the chosen endpoint, the silhouettes overlap across 87% of E1-7’s area. Keeping both extrusions in the same depth range would interpenetrate. The invented depth offset makes them meet as flat layers, without a recovered peg, socket or keyed fit. The thin neural meshes give no dependable fit either. |

A builder could use the proxy to replay the printed arrow. The model gives them no trustworthy new view of where or how to seat the part. The flat, well-separated tomahawk drawings made this a favorable case for separating silhouettes. This was a one-kit, one-step visual test without physical parts, dimensional ground truth, or a builder study.

## Time and cost per kit

| Work | Measured on this Mac or estimated for a repeat |
| --- | --- |
| One-time setup | About 1.6 GiB of TripoSR weights, 168 MiB for U²-Net, and a 1.1 GiB Python environment. Downloads and Mac compatibility work are excluded from the timings below. |
| Hero generation | 17.5 s from process start to end for the initial cover and grayscale pair, using prepared inputs. Their automatic masks took 1.1 s and 0.3 s once the mask model was loaded. The cleaned grayscale retry took 8.0 s end to end with a prepared cutout, including 3.6 s for inference and mesh extraction. Budget **5–15 min of operator time per kit** for a crop, cleanup, and orbit review. This is an estimate from one kit. |
| Step geometry | Neural inference and extraction took **2.4–3.1 s per isolated part** after model load. The contour extrusion and 13-frame export took under 0.2 s from the prepared panel crop and authored path. Budget **2–5 min of operator time per simple two-part panel** for cropping, annotation removal, path placement, and inspection. At 50 comparable panels, that would be roughly **1.7–4.2 operator hours** per kit for proxies. Complex assemblies and fit validation are outside that estimate. |
| Direct spend | **$0** in paid services or API usage. Operator time and electricity are excluded. There is no measured cost per kit for accurate assembly geometry because no tested method produced it. |

Another model or calibrated multi-view images could improve surface quality. This experiment gives no evidence that single-view generation can recover the hidden mating geometry and validated motion a step viewer needs.
