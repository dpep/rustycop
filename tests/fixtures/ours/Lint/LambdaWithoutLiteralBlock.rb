#--- {"source": "lambda(&a)\nlambda(&proc {})\nlambda(&:a)\nlambda(a)\na.lambda(&b)\na.lambda(&:b)\nlambda { }\n"}
#--- {"source": "a { lambda(&b) }\na { c; lambda(&b) }\na { lambda(&_1) }\nlambda(&a).b\nlambda &a\ndef a(&) = lambda(&)\nlambda(a, &b)\n"}
#--- {"source": "lambda(\n  &a\n)\nlambda(\n  # b\n  &a\n)\nlambda(&a(<<~B))\n  c\nB\nlambda(&a { # b\n  c\n})\n"}
