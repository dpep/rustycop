#--- {"source": "a.+(b)\na.+ b\na.+b\na.+(b, c)\na.+\na&.+(b)\na::+(b)\nA.+(b)\na.+(*b)\na.+(&b)\na.+(**b)\na.+(b: 1)\na.+({})\na.+ { }\na.-@\na.==(nil)\n"}
#--- {"source": "a.+(b).c\na.+(1).c\nc(a.+(1))\nc(a.+(b))\nc a.+(b)\nc(a.+(nil))\nc(a.+(self))\nc(a.+([]))\nc(a.+([1]))\nc(a.+(''))\nc&.d(a.+(1))\n[a.+(1)]\n"}
#--- {"source": "a.+(b).+(c)\na + b.+(c)\na.+(b) + c\na.+ b.+ c\nd[a.+(b)]\nd.e(a.+(b))\nd.e(1, a.+(b))\na.+(b) { }\n"}
#--- {"source": "a.+(b,)\na.+(\n  b, # c\n)\na.+(\n  b # c,\n)\na.+(b ,\n)\na.+(\n  b\n).c\n"}
#--- {"source": "a\n  .+(b)\na.\n  +(b)\na.+(<<~B)\n  b\nB\na.+(b) ? c : d\n(a.+(b))? c : d\na.+(b).c ? 1 : 2\n"}
