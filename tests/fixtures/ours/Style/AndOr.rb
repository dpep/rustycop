#--- {"source": "if a and b or c\nend\nfoo if a or b\nfoo while a and b\nbegin; foo; end until a or b\nx = (a and b) ? 1 : 2\nfoo and bar\n"}
#--- {"source": "if (foo a and b) and (c; d or e)\nend\nif not a or b 1, 2\nend\nif a[1] and a.b = 1 or a.b == 1\nend\n"}
#--- {"source": "def z\n  while z do\nfoo and return\nfoo 1 and return 2\nfoo or a = 1\nfoo or a.b = 1\nfoo or a[1] = 2\nfoo or raise 'a'\nfoo or super\nfoo or super 1\nfoo or next\nfoo or !bar 1\nfoo or !bar\nnot foo 1 or bar\n  end\nend\n", "config": {"EnforcedStyle": "always"}}
#--- {"source": "a and b or c\na or (b and c)\na and (b or c)\nif a and b || c then end\nx = a and b\na < 1 and b\na.+(1) and b 2\na.b 1 and c\n", "config": {"EnforcedStyle": "always"}}
#--- {"source": "def z\n  while z do\na { } and b { }\na { }.b 1 or c\na 1 do\nend or b\nfoo ?a or b\nfoo ? a : b or c\ndefined? a or b\na..b or c\nyield 1 or yield\na in b or c\na\\\n  1 or b\n  end\nend\n", "config": {"EnforcedStyle": "always"}}
