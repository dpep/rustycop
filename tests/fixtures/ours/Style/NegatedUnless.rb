#--- {"source": "a unless !b\na unless not b\na unless !!b\na unless (c; (!b))\nunless !a then b else c end\nunless !é\n  b\nend\na if !b\n"}
#--- {"source": "unless !a\n  b\nend\nb unless !a\n", "config": {"EnforcedStyle": "prefix"}}
#--- {"source": "unless !a\n  b\nend\nb unless !a\n", "config": {"EnforcedStyle": "postfix"}}
