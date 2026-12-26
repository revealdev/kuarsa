APP = build/Kuarsa.app
BIN = $(APP)/Contents/MacOS
.PHONY: test app run proof

test:
	python3 scripts/boundaries.py
	cargo generate-lockfile
	@echo BEGIN-LOCK && cat Cargo.lock && echo END-LOCK
	cargo test --workspace --locked -- --nocapture

app:
	MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --locked --release -p kuarsa-bridge
	mkdir -p $(BIN) $(APP)/Contents/Resources build/Kuarsa.iconset
	xcrun swift scripts/icon.swift
	iconutil -c icns build/Kuarsa.iconset -o $(APP)/Contents/Resources/Kuarsa.icns
	cp macos/Info.plist $(APP)/Contents/
	MACOSX_DEPLOYMENT_TARGET=14.0 xcrun swiftc -swift-version 5 -O -whole-module-optimization -import-objc-header macos/Kuarsa.h macos/*.swift \
		-L target/release -lkuarsa_bridge -framework AppKit -framework Security -o $(BIN)/Kuarsa
	codesign --force --sign - $(APP)

run: app
	open $(APP)

proof: app
	$(BIN)/Kuarsa --proof
	test -s build/editor.png && test -s build/search.png && test -s build/reading.png
	ditto -c -k --keepParent $(APP) build/Kuarsa.zip
