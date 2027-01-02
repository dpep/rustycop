#--- {"source": "case\nwhen a then b\nwhen c, d then e\nelse f\nend\n"}
#--- {"source": "x = case\n    when a, b\n      c\n    end\n"}
#--- {"source": "case # a\nwhen b # c\n  d\nend\n"}
#--- {"source": "foo(case\nwhen a || b, c && d\n  1\nend)\ncase\nwhen a\n  return 1\nend\n"}
#--- {"source": "case\n# c\nwhen a, b = 1 then 1\nend\ncase a\nwhen b then 1\nend\n"}
