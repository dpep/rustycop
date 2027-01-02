#--- {"source": "a.dig(1).dig(2)\na&.dig(1)&.dig(2, 3).dig(4)\ndig(1).dig(2)\na.dig(1).dig\na.dig(1).dig(b: 1)\na.dig(1).dig(&b)\na.dig(1).b.dig(2)\na.dig(*b).dig(2)\na.dig(1)\na.dig(a.dig(1).dig(2)).dig(3)\na.dig 1\ndef a(...) = b.dig(...).dig(1)\ndef a(...) = b.dig(1).dig(...)\n"}
#--- {"source": "a.dig(1) # b\n .dig(2) # c\na\n  .dig(1)\n  # d\n  .dig(2)\n  # e\n  .dig(3)\nb\n"}
#--- {"source": "a.dig(<<~B).dig(1)\n  b\nB\na.dig(<<~B)\n  b\nB\n  .dig(1)\na.dig(b(<<~B) # c\n  b\nB\n).dig(1)\n"}
#--- {"source": "a { b.dig(1) # c\n .dig(2) }\n[a.dig(1). # b\n  dig(2), # c\n  d]\n"}
