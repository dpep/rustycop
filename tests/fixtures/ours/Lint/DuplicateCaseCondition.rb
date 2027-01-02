#--- {"source": "case a\nwhen b, c, b\nwhen *d, c then e\nwhen *d\nwhen 1.0, 1, 1.0, 'a', \"a\", :a, %q(a)\nelse b\nend\n"}
#--- {"source": "case\nwhen a&.b, a.b\nwhen a . b\nwhen a.b()\nend\ncase a\nin 1 then b\nin 1 then c\nend\n"}
#--- {"source": "case a\nwhen 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 3, 0x4, 3\n  b\nend\n"}
