#--- {"source": "a = *1\na = *'a'\na = *\"a#{1}\"\na = *1.0\na = *[1, 2]\na = *[]\na = *b\na = *Array.new(1)\na = *Array.new(1) { 2 }\na = *Array.new(1), 2\na = [*Array.new(1)]\na = [*Array.new(1), 2]\n*a = *[1]\na, b = *[1, 2]\n"}
#--- {"source": "foo(*[1, 2])\nfoo(*%w[a b])\nfoo(*%i[a b])\nfoo(*[])\nfoo(*1)\nfoo(*Array.new(1))\na.foo *[1]\nsuper(*[1])\n[*[1, 2], 3]\n[*%w[a b]]\n[*1]\n"}
#--- {"source": "case a\nwhen *[1, 2] then 1\nwhen *%w[a b], 1 then 2\nwhen *1 then 2\nend\nbegin\nrescue *[A, B]\nrescue *C\nend\nreturn *[1]\n"}
#--- {"source": "a = [*%W[a b#{1}], *%I[c d]]\n@a, $b = *Array.new(1)\n[*Array.new(1)]\n"}
#--- {"source": "foo(*%w[a b])\nfoo(*%i[a b])\nfoo(*%W[a b], *%I[a])\n[*%w[a]]\n", "config": {"AllowPercentLiteralArrayArgument": false}}
