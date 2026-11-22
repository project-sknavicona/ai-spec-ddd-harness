"""import settlement.infrastructure.hidden  docstring の中は依存にならない"""
import importlib
from ..infrastructure import ledger
# from ..infrastructure import hidden

class Settlement:
    def load(self, name):
        return importlib.import_module(name)
