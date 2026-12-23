# Changelog

## [1.1.1](https://github.com/fulldecent/zellij-tab-bar-ng/compare/v1.1.0...v1.1.1) (2026-12-23)


### Bug Fixes

* classify skipped commits by subject and ignore superseded pending releases ([8da90ce](https://github.com/fulldecent/zellij-tab-bar-ng/commit/8da90ceadd89446d42d21c6037d865d2cd4fcf92))
* match mixed-case feat, fix, and perf subjects ([7d9ff5e](https://github.com/fulldecent/zellij-tab-bar-ng/commit/7d9ff5e6ca2e8e1505e4ad0448fbedd680319c79))
* refresh the skipped-release baseline and keep tags on main ([fe6baa4](https://github.com/fulldecent/zellij-tab-bar-ng/commit/fe6baa4e49e8c8f8e3eef60406661571fbd08a92))
* skip the release scan when HEAD is already published ([8a4724e](https://github.com/fulldecent/zellij-tab-bar-ng/commit/8a4724e465abc994247b8cb5378707a7a0242667))
* treat a draft release as still unpublished ([b72ae37](https://github.com/fulldecent/zellij-tab-bar-ng/commit/b72ae37a3b5d598cd0750454e6a80029b48d1a91))
* use a published release or the bootstrap tag as the scan baseline ([1612ea2](https://github.com/fulldecent/zellij-tab-bar-ng/commit/1612ea2e12cc7b29a9634faa2a551ebdf4cdc907))
* use an unreleased version tag as the bootstrap scan baseline ([7deafaa](https://github.com/fulldecent/zellij-tab-bar-ng/commit/7deafaa8841fc1dfd9b547d6f0867fbe2c14d192))

## [1.1.0](https://github.com/fulldecent/zellij-tab-bar-ng/compare/v1.0.0...v1.1.0) (2026-12-22)


### Features

* drag tabs and dim a nested session ([cf644ff](https://github.com/fulldecent/zellij-tab-bar-ng/commit/cf644ffab2e44804e1708a4dd471dda0f59a2454))
* drag tabs and dim a nested session ([e7d2957](https://github.com/fulldecent/zellij-tab-bar-ng/commit/e7d2957484c2583b2c8e7327f2087af66311c0c4))


### Bug Fixes

* dim a nested session with unselected italic ribbons ([08f9bd9](https://github.com/fulldecent/zellij-tab-bar-ng/commit/08f9bd94a68156d2f6d139c477739719a6ca6d43))
* keep nested-session italic after SGR resets ([5264417](https://github.com/fulldecent/zellij-tab-bar-ng/commit/5264417e1ba88d6d63f54dafb5d85711918f91cf))
* settle a clamped drag after a tab closes ([267da9b](https://github.com/fulldecent/zellij-tab-bar-ng/commit/267da9b0ffce1de83fb56eee7becacd34ec0b2e2))
* settle a drag after a later navigation or clamped move ([798ca1a](https://github.com/fulldecent/zellij-tab-bar-ng/commit/798ca1abcb8172595c5100d40098352069bfc449))

## [1.0.0](https://github.com/fulldecent/zellij-tab-bar-ng/compare/v0.2.1...v1.0.0) (2026-12-02)


### Features

* attest the download URL and the latest manifest ([e5d4c2f](https://github.com/fulldecent/zellij-tab-bar-ng/commit/e5d4c2f6df60dae863dda7d09366f44c87ac0225))
* open or rename a tab on double-click ([12d6732](https://github.com/fulldecent/zellij-tab-bar-ng/commit/12d67327d9a989c0ec03adae89db7ba73643d2d6))
* open or rename a tab on double-click ([66ca03e](https://github.com/fulldecent/zellij-tab-bar-ng/commit/66ca03eaa2e5e4290eb2c2abd6b6782b88985f27))
* paint hover from the theme ribbon ([913ffb8](https://github.com/fulldecent/zellij-tab-bar-ng/commit/913ffb8ad66f190a17707f78a055e0ca02c0d733))
* paint hover from the theme ribbon ([f078d6e](https://github.com/fulldecent/zellij-tab-bar-ng/commit/f078d6e17443404f5c08cd7c51b125894c783780))


### Bug Fixes

* close a click on the tab that was pressed ([8733bd5](https://github.com/fulldecent/zellij-tab-bar-ng/commit/8733bd5260b778d684aba44b2aa0564ee4a38212))
* drop a deferred tab switch when a double-click navigates ([f8b722c](https://github.com/fulldecent/zellij-tab-bar-ng/commit/f8b722cb003cec54f8cd69ee8ad0a862ac47ea5b))
* guard draft recovery against the wrong release ([9a320cf](https://github.com/fulldecent/zellij-tab-bar-ng/commit/9a320cfdbab5e8daead0bffa18294dcc1b259892))
* honor the host double-click and one control action ([5e6a919](https://github.com/fulldecent/zellij-tab-bar-ng/commit/5e6a919bb559e825797e56864bc92cbdc6236ac6))
* keep a double-click on the press that started it ([0425d1a](https://github.com/fulldecent/zellij-tab-bar-ng/commit/0425d1a73c741dd1d0dfcdbe0223f37c52362db4))
* keep a held control through a double-click ([c9e92ed](https://github.com/fulldecent/zellij-tab-bar-ng/commit/c9e92ed91aafadb33e11f39bbb91ff08619e178f))
* keep a tab selection when its column is clicked again ([f475237](https://github.com/fulldecent/zellij-tab-bar-ng/commit/f475237fc8de679062de3af6a8a38d8402498f3c))
* keep a tab selection when the second click lands on empty space ([3168934](https://github.com/fulldecent/zellij-tab-bar-ng/commit/31689347ee0cd7394c643f4fc1a7ead408e2c8e4))
* keep the first click through a double-click ([dae1a2f](https://github.com/fulldecent/zellij-tab-bar-ng/commit/dae1a2f76108b0d9cc56df44b340f64d1f87f9df))
* make the latest reference a valid resource descriptor ([97feab8](https://github.com/fulldecent/zellij-tab-bar-ng/commit/97feab86920ef6dc143680798c553aedbd372b2d))
* open one tab when a third press completes the pair ([9d0d58e](https://github.com/fulldecent/zellij-tab-bar-ng/commit/9d0d58e49602778738b6cf48937ee6cdb913e420))
* page through stored bundles and keep a valid draft ([cb43635](https://github.com/fulldecent/zellij-tab-bar-ng/commit/cb43635844e571a009b8728146232337faab3398))
* paint plus hover text from the theme ribbon ([a742449](https://github.com/fulldecent/zellij-tab-bar-ng/commit/a7424496fabf0619f5c2a544fc69da506e77842f))
* pair clicks the way the host counts them ([0d0ae1c](https://github.com/fulldecent/zellij-tab-bar-ng/commit/0d0ae1c841942186618d086d99f4e923cf2c5814))
* publish a recovered draft on the verified commit ([66ace1b](https://github.com/fulldecent/zellij-tab-bar-ng/commit/66ace1b030fed5d5aecdf99f2e4a73002205b0e8))
* publish a verified draft and delete a broken one ([c55598f](https://github.com/fulldecent/zellij-tab-bar-ng/commit/c55598fe176f29ad4b53d06662ad74eca0f0ad0f))
* publish the release before storing its attestations ([1d4ed7d](https://github.com/fulldecent/zellij-tab-bar-ng/commit/1d4ed7d8aa117584604e393d698e1aff24bc9f21))
* recover a draft before its tag exists ([2245eb0](https://github.com/fulldecent/zellij-tab-bar-ng/commit/2245eb0ccd27a6088949c21382038636f6292324))
* require the stored attestation to match the local bundle ([ebb7368](https://github.com/fulldecent/zellij-tab-bar-ng/commit/ebb73680c769a8a63f3b4448f18b0c442339cfe8))
* resume attestation upload from the published sidecar ([1792d5b](https://github.com/fulldecent/zellij-tab-bar-ng/commit/1792d5b6a60882a810ae37244cf63d393e878395))
* run a deferred control click when the next press is its own ([1f2ed6f](https://github.com/fulldecent/zellij-tab-bar-ng/commit/1f2ed6fe393f11e0dd422e310f36e374f468267d))
* run a held new tab when the next press is outside the host window ([4031cf8](https://github.com/fulldecent/zellij-tab-bar-ng/commit/4031cf831f560155f84a0060cd63d3d446acd2d1))


### Miscellaneous Chores

* set the next release to 1.0.0 ([dd41896](https://github.com/fulldecent/zellij-tab-bar-ng/commit/dd418964a0649d501134505641e40126de21cd2d))

## [0.2.1](https://github.com/fulldecent/zellij-tab-bar-ng/compare/v0.2.0...v0.2.1) (2026-11-19)


### Bug Fixes

* install the toolchain before selecting cargo ([d4d8aa3](https://github.com/fulldecent/zellij-tab-bar-ng/commit/d4d8aa355d49fa733068c7121704dc2c13b8a8e0))
* stop the snapshot script when rustup which fails ([653009a](https://github.com/fulldecent/zellij-tab-bar-ng/commit/653009a25842d7bc4f760741c9979a670fe6e1f1))

## [0.2.0](https://github.com/fulldecent/zellij-tab-bar-ng/compare/v0.1.0...v0.2.0) (2026-11-16)


### Features

* paint tab ribbons from the theme ([678490f](https://github.com/fulldecent/zellij-tab-bar-ng/commit/678490fafe6c7ddc4e6cbb702dc118f80d317240))
* paint tab ribbons from the theme ([140ab2f](https://github.com/fulldecent/zellij-tab-bar-ng/commit/140ab2f408a02a30eeb592b54af3c0c4c33716c9))

## 0.1.0 (2026-10-13)


### Features

* add first implementation ([0093dfe](https://github.com/fulldecent/zellij-tab-bar-ng/commit/0093dfecf4ee06e4285a867a6c993fca0aa48641))

## Changelog

## Unreleased

- Ribbon tab bar from the prior tab-bar-ribbons sources, on the zellij-plugin-template layout.
- Session placard, overflow `← +N` / `+N →`, clickable tabs, and a `+` button. The line is never wider than the screen.
- README pictures are SVG from Zellij Plugin Snapshot. The 80-column picture is screenshot.svg. Width, overflow, and plus-hover pictures sit beside their YAML scripts.
