#--- {"source": "def a\n  super b, c\n  super   b\n  super *b, &c\n  super &b\n  super b do\n  end\n  super b: 1\n  super(b)\n  super()\n  super\n  super (b), c\n  super \\\n    b\n  super [b]\nend\n"}
#--- {"source": "def a\n  super <<~B, c\n    d\n  B\nend\n"}
