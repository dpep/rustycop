#--- {"source": "if a\n  b\nelse\n  if c\n    d\n  end\nend\n"}
#--- {"source": "if a\n  b\nelse\n  c if d\nend\n"}
#--- {"source": "if a\n  b\nelse c if d\nend\n"}
#--- {"source": "if a\n  b\nelse\n  # c\n  if d\n    e\n  end\nend\n"}
#--- {"source": "if a\n  b\nelse # c\n  if d\n    # e\n    f # g\n    # h\n  else\n    i\n  end\nend\n"}
#--- {"source": "if a\n  b\nelse\n  if c then d else e end\nend\n"}
#--- {"source": "if a\n  b\nelse\n  if c\n  end\nend\n"}
#--- {"source": "if a\n  b\nelse\n  if c; d; end\nend\n"}
#--- {"source": "if a\n  b\nelse\n  if c\n    d; e\n  end; end\n"}
#--- {"source": "if a\n  b\nelsif c\n  d\nelse\n  if e\n    f\n  else\n    if g\n      h\n    end\n  end\nend\n"}
#--- {"source": "unless a\n  b\nelse\n  if c\n    d\n  end\nend\nif a\n  b\nelse\n  unless c\n    d\n  end\nend\nif a\n  b\nelse\n  c ? d : e\nend\nif a\n  b\nelse\n  if c\n    d\n  end\n  e\nend\n"}
#--- {"source": "if a\n  b\nelse\n  if c &&\n     d\n    e\n    f\n  end\nend\n"}
#--- {"source": "if a\n  b\nelse\n  c if d\nend\nif a\n  b\nelse\n  if c\n    d\n  end\nend\n", "config": {"AllowIfModifier": true}}
