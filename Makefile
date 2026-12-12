PYTHON ?= python3
PYTHON_ABS := $(if $(findstring /,$(PYTHON)),$(abspath $(PYTHON)),$(PYTHON))
DEMOS ?= $(shell $(PYTHON) -c "import json; print(' '.join(d['id'] for d in json.load(open('manifest.json'))['demos']))")

.PHONY: all $(DEMOS)
all: $(DEMOS)

$(DEMOS):
	$(MAKE) -C $@ PYTHON=$(PYTHON_ABS)
