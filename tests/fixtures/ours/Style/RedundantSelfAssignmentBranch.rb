#--- {"source": "a = if b then a else c end\na = b ? c : a\na = unless b then a else c end\na = unless b then c else a end\n"}
#--- {"source": "a = b ? a : a\na = if b then a end\na = if b then else a end\na = if b then c else end\n"}
#--- {"source": "a = if b\n  a\nelsif c\n  d\nend\na = if b\n  c\nelsif d\n  e\nelse\n  a\nend\n"}
#--- {"source": "a = b ? (c) : a\na = b ? () : a\na = b ? a : <<~A\n  a\nA\nc\n"}
#--- {"source": "b && a = c ? a : 1\nb = a = c ? a : 1\nd(a = c ? a : 1)\n[a = c ? a : 1]\n(a = c ? a : 1)\n"}
#--- {"source": "begin\n  a = b ? a : 1\nrescue\n  a = b ? a : 1\nelse\n  a = b ? a : 1\nensure\n  a = b ? a : 1\nend\n"}
#--- {"source": "(a = b ? a : 1) rescue 1\n1 rescue (a = b ? a : 1)\n1 rescue a = b ? a : 1\n"}
#--- {"source": "if b\n  a = b ? a : 1\nelse\n  a = b ? a : 1\nend\na = b ? a : 1 if c\na = b ? a : 1 while c\nwhile a = b ? a : 1\nend\nbegin a = b ? a : 1 end while c\n"}
#--- {"source": "case b\nwhen 1 then a = b ? a : 1\nelse a = b ? a : 1\nend\ncase b\nin 1 then a = b ? a : 1\nelse a = b ? a : 1\nend\nfor c in d do a = b ? a : 1 end\nc ? a = b ? a : 1 : 2\n"}
#--- {"source": "def c = a = b ? a : 1\nc { a = b ? a : 1 }\n-> { a = b ? a : 1 }\nclass C; a = b ? a : 1; end\n"}
#--- {"source": "@a = b ? @a : 1\na, c = b ? a : 1\na += b ? a : 1\na = b ? a() : 1\n"}
