import re
import sys
import xml.etree.ElementTree as tree


def middle(bounds):
    left, top, right, bottom = map(int, re.findall(r"\d+", bounds))
    return (left + right) // 2, (top + bottom) // 2


wanted = sys.argv[1] if len(sys.argv) > 1 else None
parts = [
    (node.get("text"), node.get("content-desc"), node.get("bounds"))
    for node in tree.fromstring(sys.stdin.read()).iter("node")
    if node.get("text") or node.get("content-desc")
]

if wanted is None:
    for text, spoken, bounds in parts:
        print(bounds, repr(text), repr(spoken))
else:
    found = [bounds for text, spoken, bounds in parts if wanted in (text, spoken)]

    if not found:
        sys.exit(f"not on the screen: {wanted}")

    print(*middle(found[0]))
