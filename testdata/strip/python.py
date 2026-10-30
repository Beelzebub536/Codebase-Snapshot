#!/usr/bin/env python3
# Module comment
"""Module docstring stays unless docstrings are stripped."""

import re  # end-of-line comment

URL = "http://example.com/#anchor"  # hash inside string
PATTERN = re.compile(r"#\d+")
TEXT = '''
# not a comment, inside a triple-quoted string
'''


def greet(name):
    """Function docstring."""
    # inside the function
    return f"Hello, {name} # still a string"
