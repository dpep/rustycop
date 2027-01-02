#--- {"source": "a ||= (\n  b\n  c\n)\na ||= (b; c)\na ||= begin\n  b\nend\na ||= (b\n  c)\n@a ||=\n  (b\n  c\n  )\n"}
#--- {"source": "a ||= begin\n  b\n  c\nend\na ||= (\n  b\n)\nfoo.a ||= begin\n  # b\n  c end\n", "config": {"EnforcedStyle": "braces"}}
