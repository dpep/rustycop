#--- {"source": "A === b\nA::B === b + 1\nA === -b\nA === !b\nA === b.c\nA === b[1]\nA === (b = 1)\nAB === c\nÀÉ === c\nÀé === c\nA_1 === c\n/a/ === b\na === b\na.===(b)\nA.===(b, c)\nA&.===(b)\n(1..2) === b\n(1..) === b\n('a'..'b') === é\n(a; 1..2) === b\n[1] === b\nself.class === b\nself.class === (b ? c : d)\nself.class(1) === b\n"}
#--- {"source": "A === b\nself.class === b\na === b\n", "config": {"AllowOnConstant": true, "AllowOnSelfClass": true}}
#--- {"source": "('a'..'b') === c\n", "ruby": "2.7"}
