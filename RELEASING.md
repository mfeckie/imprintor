# Releasing

1. In a pull request, set the new `@version` in `mix.exs` and rename the changelog's `## Unreleased` heading to `## <version>`.
2. Merge it to `main`.

`.github/workflows/release.yml` then builds the precompiled NIFs, creates the tag and GitHub release, generates the checksum file from the released NIFs and publishes the package and docs to Hex. Don't create the tag yourself. Pushes that don't change the version release nothing.

To test the NIF builds without releasing, run the workflow by hand: `gh workflow run release.yml --ref <branch>`.

## If a release fails

Re-run the failed jobs of the same run. Each step skips what is already done. If the fix needs a new commit, first delete the tag and its GitHub release: `gh release delete <version> --cleanup-tag`. This is only safe while the version isn't on hex.pm.

## Setup

Publishing uses Hex's [Workload Identity](https://hex.pm/docs/workload-identity) (trusted publishing), so no API key is stored. It needs:

- a GitHub environment named `release`, with deployments restricted to `main`
- a workload identity on the package's hex.pm page, under Settings > Workload identities: owner `mfeckie`, repository `imprintor`, workflow `release.yml`, environment `release`
- no `HEX_API_KEY` in the workflow, because it would take precedence
