#--- {"source": "if (a)\nend\nunless (a)\nend\nfoo if (a)\nwhile (a) do end\nuntil (a)\nend\nif (a) && b\nend\nif (a = 1)\nend\nif (a; b)\nend\nif(a)\nend\nif (a)then b end\nx if(a)\nif (a rescue b)\nend\nif (a while b)\nend\nif (a do end)\nend\nif (a and b)\nend\nif ((a))\nend\n(a) ? 1 : 2\nif (\n  a\n)\nend\nif ()\nend\n"}
#--- {"source": "if (a = 1)\nend\nif ((a = 1))\nend\n", "config": {"AllowSafeAssignment": false}}
#--- {"source": "if (a &&\n    b)\nend\nif (a\n  )\nend\nif (a)\nend\n", "config": {"AllowInMultilineConditions": true}}
