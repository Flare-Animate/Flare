# Flare docs

Flare is a free animation suite that feels familiar to Adobe Animate and Flash users. The modern Animate workspace comes first; classic
Flash workspaces and OpenToonz-inspired features follow once the core workflow is solid.

- [ARCHITECTURE.md](ARCHITECTURE.md): crates, the document model, editing, storage, frontends, known gaps
- [ENGINEERING.md](ENGINEERING.md): toolchain, conventions, verification, reference code policy
- [UI.md](UI.md): the interface, its icons, and how planned features are shown before they exist
- [PERFORMANCE.md](PERFORMANCE.md): how the editor stays responsive, measurements, and the rules new work follows
- [BUILDING.md](BUILDING.md): how to build and run on each platform, with the toolchain and submodule
- [GAME.md](GAME.md): the game description (entities, components, systems), game runs under scripted input, and the game export
- [DISCORD.md](DISCORD.md): Discord Rich Presence on the desktop: what is sent, the build-time application id, and how to turn it off
- [WEB.md](WEB.md): the browser build, what it shares with the desktop and what is missing
- [TESTING.md](TESTING.md): what is tested, how, and in CI
- [RELEASE.md](RELEASE.md): release checklist, packaging, the manual smoke test
- [SURFACES.md](SURFACES.md): what the desktop app, the browser build, the command line and the MCP server each do, and the gaps
- [SHADERS.md](SHADERS.md): the portable shader graph API and JSON format, current bounds, and unsupported source formats
- [experimental/VIEWSPACE.md](experimental/VIEWSPACE.md): ViewSpace Keys, multi-view 2D interpolation: the full spec, what is built, every stub id (experimental, unstable, not in the document)

- [MOHO.md](MOHO.md): Moho and Anime Studio projects and BVH: what is read, verified, and still a gap
- [WICK.md](WICK.md): Wick Editor projects (`.wick`): the zip layout, what is imported, what is reported, and what is spec-only
- [ANICRAFT.md](ANICRAFT.md): AniCraft documents (`.anicraft`): the envelope, what is imported, what is reported, and the limits
- [PARITY.md](PARITY.md): what the archived C++ project had and what Flare does with it
- [ROADMAP.md](ROADMAP.md): milestones, what is done, and the next independent branches
- [BACKLOG.md](BACKLOG.md): the reference backlog: what the absorbed and upstream projects have, the licences, and the work packages
- [ORIGINAL-GAPS.md](ORIGINAL-GAPS.md): what the archived C++ tree in `original/` has beyond Flare: content, tools, effects, export formats, with size, value, licence and surface
- [FLASH-FORMATS.md](FLASH-FORMATS.md): the legacy Flash family (SWF, FLA in both forms, XFL): what is read, the sample runs and their results, and the gaps
- [INDUSTRY-FORMATS.md](INDUSTRY-FORMATS.md): the tools beside Animate (Harmony `.xstage`, After Effects, TVPaint, Clip Studio, Blender, Illustrator, Character Animator): what is read and what is refused by name
- [decisions/RENDERER.md](decisions/RENDERER.md): why vello_cpu is the CPU rasterizer
- [decisions/LOSSLESS.md](decisions/LOSSLESS.md): why an opened file is kept whole and how an unchanged export is the original
- [decisions/UI-STACK.md](decisions/UI-STACK.md): egui, winit, wgpu and the native macOS menu

Docs describe what is true now plus accepted near-term plans. When behaviour changes,
change the doc in the same commit.
