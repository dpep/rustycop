# Releasing

The crate is published by hand, and a tag publishes the gems. The crate comes first, because the source gem compiles it.

1. Set the version in `Cargo.toml`, `lib/rustycop/version.rb` and `claude/.claude-plugin/plugin.json`, and run
   `cargo check`, which updates `Cargo.lock`. In `CHANGELOG.md`, rename `## Unreleased` to the version and date.
2. Run `./script/check.sh`, commit, and push to main.
3. Try it: `gh workflow run release.yml`. This builds and tests all gems and says what it would push. It can't push:
   only a tag starts the job with the credentials. It reports that crates.io lacks the version, which is right at this
   point.
4. `cargo publish --locked`
5. Tag that commit with the bare version, `git tag 0.1.0`, and push the tag. The gems follow, then the GitHub release.

**If it stops halfway**, run the failed jobs again: `gh run rerun RUN --failed`. What rubygems.org has is skipped. If a
version can't be completed, yank its gems, one `gem yank rustycop -v VERSION --platform PLATFORM` each, and release the
next one. A version that was pushed can't be pushed again.

The trusted publisher on rubygems.org names `release.yml` and the environment `rubygems`. Renaming either, or moving the
job that pushes to another file, locks us out.
