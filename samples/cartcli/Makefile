.PHONY: test demo run clean

test:
	python3 test_cartcli.py -v

demo:
	rm -f store.json
	python3 cartcli.py --script \
	  register mira market \
	  login mira market \
	  catalog \
	  add TEA-01 2 \
	  add MUG-02 1 \
	  cart \
	  logout

run:
	python3 cartcli.py

clean:
	rm -f store.json
