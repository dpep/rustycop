#--- {"source": "def z\n while z do\n1 && a\nnil || a\na && 1\nnil && a\n1 && return\nnil || (a; break)\n1 && (2 && a)\n!1\n!!1\n!(1 || a)\n!(1 && a)\nnot(a || nil)\n1.!\n!(a; 1)\nend end\n"}
#--- {"source": "if 1\n  a\nend\nif nil then a end\nif 1 then a else b end\nunless nil then a else b end\nunless 1\n  a\nend\na if 1\na if nil\n1 ? a : b\nnil ? a : b\nx = (a if nil)\nif 1\nelse\n  a\nend\nif 1\nend\n"}
#--- {"source": "if a\n  b\nelsif 1\n  # c\n  d # e\nelse\n  f\nend\nif a\n  b\nelsif nil\n  c\nelse\n  d\nend\nif nil\n  a\nelsif b\n  c\nelse\n  d\nend\nif a\n  b\nelsif nil\n  c\nend\n"}
#--- {"source": "if a\n  b\nelsif 1 # c\n  # d\n\n  # e\n  f g # h\nelsif i\n  j\nend\nif a\nelsif 1\n  b\n  # c\n  d\nend\nif a\nelsif 1\nend\nif a\nelsif nil\n  b\nelsif c\n  d\nend\n"}
#--- {"source": "while 1\n  a\nend\na while nil\nwhile nil\n  a\nend\nbegin; a; b; end while nil\nbegin; a; end while 1\nbegin; break; end while nil\nbegin; a { break }; end while nil\nuntil nil do a end\nuntil 1\n  a\nend\nbegin; a; end until 1\nbegin; nil; end until nil\nwhile true do a end\nuntil false do a end\nbegin; end until 1\n"}
#--- {"source": "case 1\nwhen a then b\nend\ncase [1, [a]]\nwhen a then b\nend\ncase \"#{a}\"\nwhen a then b\nend\ncase a || 1\nwhen a then b\nend\ncase\nwhen 1, 'é' then b\nwhen 1, a then b\nend\ncase []\nwhen a then b\nend\n"}
#--- {"source": "if 1\n  if nil then a end\nend\nif a then nil && b end\nnil && a if 1\n(1 && a) && 2\nx = while nil do end\nfoo(a ? 1 && b : c)\n"}
#--- {"source": "case 1\nin a then b\nend\ncase 1\nin 2 then b\nend\ncase a\nin 1 then b\nend\n", "ruby": "3.3"}
#--- {"source": "if a\nelsif 1\n  () # b\nend\nif a\nelsif 1\n  # b\n  c # d\nend\nif a\nelsif 1\n  # b\n  c # d\n  e # f\n  # g\nend\n"}
