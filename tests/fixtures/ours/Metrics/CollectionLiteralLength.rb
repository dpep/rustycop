#--- {"config": {"Max": 2}, "source": "[a, b]\n[a]\n%w[a b]\nc(a => b, d => e)\n{ **a, b: 1 }\nSet[a, b]\n::Set[a, *b]\nA::Set[a, b]\nSet&.[](a, b)\nSet.[](a, b)\ncase a\nin [b, c] then 1\nend\na[1, 2]\na, b = 1, 2\n"}
#--- {"why": "A limit may be written with a fraction.", "config": {"Max": 1.5}, "source": "[a, b]\n[a]\n"}
#--- {"config": {"Max": 0}, "source": "[]\n{}\nSet[]\na(b: 1)\n"}
