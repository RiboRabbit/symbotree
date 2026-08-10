# Pulse — Python research script → native C++ via Symbotree QUANT-901/902
#
# Usage:
#   python3 pulse_momentum.py
#   cargo run -p symbotree-cli -- translate samples/pulse/pulse_momentum.py --write
#   cargo run -p symbotree-cli -- generate-module samples/pulse/pulse_momentum.py --write --benchmark false

.PHONY: run translate module test-python clean

run:
	python3 pulse_momentum.py

translate:
	cd ../.. && cargo run -q -p symbotree-cli -- translate samples/pulse/pulse_momentum.py --write --validate-math false

module:
	cd ../.. && cargo run -q -p symbotree-cli -- generate-module samples/pulse/pulse_momentum.py --write --benchmark false

test-python:
	python3 -c "from pulse_momentum import demo_pulse; e,s=demo_pulse(); assert len(e)==len(s)==15; print('ok', s[-1])"

clean:
	rm -f pulse_momentum.translated.cpp pulse_momentum.module.cpp
