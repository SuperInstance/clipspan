# Corpus licences

The corpus is fetched, not vendored. Every file listed below was downloaded by tools/fetch_fixtures.py from the URL below it, and the sha256 is the hash of the bytes as they were fetched.

Fetch date of this record: 2026-12-30

## Fetched files

| file | source URL | licence | attribution | sha256 | bytes |
|---|---|---|---|---|---|
| accad_swagger.bvh | https://accad.osu.edu/sites/accad.osu.edu/files/swagger_BVH.ZIP | Creative Commons Attribution 3.0 Unported (CC BY 3.0) | Open Motion Project by ACCAD/The Ohio State University, licensed under a Creative Commons Attribution 3.0 Unported License. | a6d71b2bb754a5dce869dd1e47b2eb370afa135a4ed6a2b2e671603781027cf0 | 3014182 |
| accad_quickwalk.bvh | https://accad.osu.edu/sites/accad.osu.edu/files/quickwalk_BVH.ZIP | Creative Commons Attribution 3.0 Unported (CC BY 3.0) | Open Motion Project by ACCAD/The Ohio State University, licensed under a Creative Commons Attribution 3.0 Unported License. | 277302affa7714024497872af1766b0151747c5ee1a8025484166d9592111a6a | 3091735 |
| bvh_anim_test_simple.bvh | https://raw.githubusercontent.com/burtonageo/bvh_anim/master/data/test_simple.bvh | MIT | test_simple.bvh from the bvh_anim repository by George Burton, MIT licensed. | dcb13671cc3c71943f12f95f5b1dbc094fa5f3b1cb93017f347f32cc860213f2 | 407 |
| polysmelt_scale_channels.bvh | https://raw.githubusercontent.com/Azazel-Labs/polysmelt/main/tests/corpus/bvh/scale_channels/scale_channels.bvh | MIT No Attribution | scale_channels.bvh from the polysmelt repository by Azazel Labs LLC, MIT No Attribution. | 41926d02e61d8726b20086dfb7b6a1ad31b617c95f5fccff8a511ee2c13548e0 | 407 |

## Licence evidence

- accad_licence - https://accad.osu.edu/research/motion-lab/mocap-system-and-data - HTTP 200
  - quoted: 3: txt Performance 4: txt Performance 5: txt Performance 6: txt Open Motion Project by ACCAD/The Ohio State University is licensed under a Creative Commons Attribution 3.0 Unported License . Research Expand sidebar Research Gallery Awards, Screenings and Performances Lectures and Publications Motion Lab Research in Motion Lab MoCap Syste
- polysmelt_licence - https://raw.githubusercontent.com/Azazel-Labs/polysmelt/main/LICENSE - HTTP 200
  - quoted: MIT No Attribution Copyright 2026 Azazel Labs LLC Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software
- bvh_anim_licence - https://raw.githubusercontent.com/burtonageo/bvh_anim/master/Cargo.toml - HTTP 200
  - quoted: ile parser" keywords = ["bvh", "biovision", "parser", "animation", "skeletal"] categories = ["rendering::data-formats"] license = "MIT" exclude = ["./fuzz", "./data"] [dependencies] bstr = "0.2" lexical = "5.2" nom = "6" smallvec = "1.5" [dev-dependencies] pretty_assertions = "0.6.1" glutin = "0.26" gl = "0.14" nalgebra = "0.23"

## Sources checked and not used

| source | URL | HTTP | why it is not in the corpus |
|---|---|---|---|
| 100style | https://zenodo.org/api/records/8127870/files/100STYLE.zip/content | 200 | licence-clean (CC BY 4.0) but 1.47 GB, outside the declared corpus budget |
| sfu_nus | https://mocap.cs.sfu.ca/nusmocap/0005_Walking001.bvh | 200 | free for research only; not a redistribution grant |
| threejs_pirouette | https://raw.githubusercontent.com/mrdoob/three.js/dev/examples/models/bvh/pirouette.bvh | 200 | CMU-derived example; the licence chain of the example asset is incomplete |
| cmu_live | https://mocap.cs.cmu.edu/ | None | the live host did not answer on the fetch date |

## Hand-written synthetic files

fixtures/synthetic/ holds files written for this lane. They are ours, carry no third-party licence, and exist to cover the cases the fetched corpus does not: a joint with more than three channels, a hierarchy eight joints deep, a second unit scale, a joint without a channel declaration, a keyword in the wrong case, a channel name outside the table, a truncated file, a control byte, and a name that is not ASCII.
