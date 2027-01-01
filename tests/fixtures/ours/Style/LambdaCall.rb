#--- {"source": "é.(1)\na&.(b, *c, &d)\na::(1)\na.()\na.() { _1 }\na.(b.(c))\na.(b) + c.(d.())\na.(<<A)\nA\na.( # b\n  c)\na.(\n  b,\n  c\n)\ncall(1)\na.(b).c.(\"#{d.()}\")\n"}
#--- {"config": {"EnforcedStyle": "braces"}, "source": "é.call(1)\r\na&.call b, c: 1\r\na::call(1)\r\na.call\r\na.call { it }\r\ncall 1\r\na.call(b.call)\r\na.call += 1\r\n__END__\r\na.call\r\n"}
