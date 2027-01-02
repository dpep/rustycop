#--- {"source": "a > b ? a : b\na >= b ? b : a\na < b ? a : b\na <= b ? b : a\n"}
#--- {"source": "unless a > b then a else b end\nunless a < b\n  b\nelse\n  a\nend\n"}
#--- {"source": "if c\n  1\nelsif a > b\n  a\nelse\n  b\nend\n"}
#--- {"source": "if c\n  1\nelsif (a > b)\n  a # c\nelse\n  b\nend\n"}
#--- {"source": "((a > b)) ? a : b\n(a > b; c) ? a : b\na&.>(b) ? a : b\na.>(b, 1) ? a : b\na.>(b) ? a : b\n"}
#--- {"source": "a > a ? a : a\n1 > 1.0 ? 1.0 : 1\na.b(1) > c ? a.b( 1 ) : c\n"}
#--- {"source": "a if a > b\nif a > b then a else end\nif a > b\n  a\nelsif c\n  b\nend\n"}
