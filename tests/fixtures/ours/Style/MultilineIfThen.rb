#--- {"source": "if a then\n  b\nend\nunless a  then # c\n  b\nend\nif a then b\nelse c end\nif a then\nend\nif a\n  then\n  b\nelsif c then\n  d\nelsif e then f\nend\n"}
#--- {"source": "if a then\nelse\n  b\nend\nunless a then\n  b\nelse\n  c\nend\nif a then b end\ncase a\nwhen b then\n  c\nend\nif é \\\nthen\n  b\nend\nif a then ()\nend\n"}
#--- {"source": "if a then b\nelsif c\nend\nif a then b\nelsif c;\n  d\nelsif e\n  f\nend\n", "ruby": "3.4"}
#--- {"source": "if a then b\nelsif c\nend\n", "ruby": "2.7"}
