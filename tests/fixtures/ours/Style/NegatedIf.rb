#--- {"source": "a if !b\na if not b\na if !!b\na if (c; !b)\na if b.!\na if b&.!\na if !(b && é)\nif !a then b else c end\nif !a\n  b\nelse\nend\nif a\nelsif !b\n  c\nend\n!a ? b : c\na unless !b\na if ()\n"}
#--- {"source": "if !a\n  b\nend\nb if !a\n", "config": {"EnforcedStyle": "prefix"}}
#--- {"source": "if !a\n  b\nend\nb if !a\n", "config": {"EnforcedStyle": "postfix"}}
