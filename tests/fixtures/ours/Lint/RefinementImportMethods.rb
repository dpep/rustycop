#--- {"source": "refine A do\n  include B\nend\n"}
#--- {"source": "refine A do\n  include B\n  prepend C\nend\na.refine(A) { prepend C, D }\nrefine(A) { self.include B }\nrefine(A) { _1; include B }\nrefine(A) { include(_1) }\nrefine(A) { a { include B } }\nrefine(A) { include }\n"}
#--- {"source": "refine A do\n  include B\nend\n", "ruby": "3.1"}
#--- {"source": "refine A do\n  include B\nend\n", "ruby": "3.0"}
