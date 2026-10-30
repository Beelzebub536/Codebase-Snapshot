#!/usr/bin/env python3

"""Module docstring stays unless docstrings are stripped."""

import re

URL = "http://example.com/#anchor"
PATTERN = re.compile(r"#\d+")
TEXT = '''
# not a comment, inside a triple-quoted string
'''


def greet(name):
    """Function docstring."""

    return f"Hello, {name} # still a string"
