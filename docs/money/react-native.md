# React Native

```sh
$ pnpm add @torso/money @ubjs/react-native@0.31.0-8
```

Add both to the app's own `package.json`, because React Native only links native code for packages
listed there. Then run `pod install` in `ios` and rebuild the app. The API is the same as on the web.

You need the New Architecture, and Android 10 (API 29) or iOS 15.1 or later. The package has Android
builds for `arm64-v8a` and `x86_64`, and iOS builds for devices and Apple silicon simulators.

## Building the native libraries

The npm package includes them. In a checkout of the repository, build them with the Android NDK or
Xcode, from `packages/money`:

```sh
$ pnpm exec ubrn build jsi2 android --config ubrn.config.yaml --release
$ pnpm exec ubrn build jsi2 ios --config ubrn.config.yaml --release
```
