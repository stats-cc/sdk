# @stats-cc/cli

The `stats` command line for the [stats.cc](https://stats.cc) Rainbow Six Siege API, as a prebuilt binary.

```sh
npm install --global @stats-cc/cli
stats login
stats profiles get Nordwind --platform pc
```

`Nordwind` is a placeholder: replace it with a real player's username, or the command fails with `404 unknown_profile`.

npm installs the binary for your platform from one of the `@stats-cc/cli-<platform>` packages: Linux x64 and arm64,
macOS x64 and arm64, and Windows x64. On any other platform, build it with `cargo install statscc-cli`.

Every command is in the [CLI's README](https://github.com/stats-cc/sdk/tree/main/cli#readme).

## License

MIT
