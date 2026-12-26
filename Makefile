APP = build/Kuarsa.app
BIN = $(APP)/Contents/MacOS
.PHONY: test app run proof

test:
	python3 scripts/boundaries.py
	cargo generate-lockfile
	@echo BEGIN-LOCK && cat Cargo.lock && echo END-LOCK
	@cargo fmt -p kuarsa -p kuarsa-markdown -p kuarsa-modal -- --emit stdout
	@echo END-FMT
	cargo test --workspace --locked -- --nocapture

app:
	MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --locked --release -p kuarsa
	mkdir -p $(BIN) $(APP)/Contents/Resources build/Kuarsa.iconset
	xcrun swift scripts/icon.swift
	iconutil -c icns build/Kuarsa.iconset -o $(APP)/Contents/Resources/Kuarsa.icns
	cp macos/Info.plist $(APP)/Contents/
	cp target/release/kuarsa $(BIN)/Kuarsa
	codesign --force --sign - $(APP)

run: app
	open $(APP)

proof: app
	$(BIN)/Kuarsa --proof
	test -s build/editor.png && test -s build/search.png && test -s build/reading.png
	test -s build/markdown.png && test -s build/vim.png
	ditto -c -k --keepParent $(APP) build/Kuarsa.zip

	@for view in markdown vim; do \
		sips -s format jpeg -s formatOptions 84 -Z 1160 "build/$$view.png" --out "build/$$view.jpg" >/dev/null; \
		echo "CAPTURE-$$view"; base64 -i "build/$$view.jpg" -b 1024; echo "END-$$view"; \
	done
