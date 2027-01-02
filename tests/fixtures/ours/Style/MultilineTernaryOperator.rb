#--- {"source": "a ? b :\n  c\nx = a ?\n  b : # d\n  c\nfoo a ?\n  b : c\nreturn a ?\n  b : c\na ? (b\n  ) : c\na.b = c ?\n  1 : 2\n"}
#--- {"source": "a ? <<~A :\n  b\nA\n  c\na ?\n b ?\n 1 : 2 : 3\n[a ?\n b : c]\n"}
#--- {"source": "a ?\n# x\n  b :\n  c # y\n"}
