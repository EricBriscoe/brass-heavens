// Starts the Harmonist's Rust worker; Trunk builds harmonist-worker.js and its .wasm beside this file.
importScripts('./harmonist-worker.js');
wasm_bindgen({ module_or_path: './harmonist-worker_bg.wasm' });
