"""The one form in which the check scripts print text that a pull request chooses.

harness.yml takes this module from a commit beside the script that imports it.
"""

import json


def quoted(text):
    """Return the text as a JSON string that holds no "##[", which the runner reads as a command anywhere in a line."""
    return json.dumps(text).replace("##[", "##\\u005b")
