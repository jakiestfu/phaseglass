# Phaseglass mark

The folded P has a single open counter and two optical faces. At 32 pixels and below the counter widens and the fine edge reflections disappear. [The drawing code](../scripts/icon.swift) is the source for all sizes.

```sh
mkdir -p target/Phaseglass.iconset
xcrun swift scripts/icon.swift target/Phaseglass.iconset --refresh
```

This regenerates the bundled [desktop icon](AppIcon.png) and [full-bleed artwork](Phaseglass.png). The Mac packaging script renders the entire icon set directly from the same paths.
