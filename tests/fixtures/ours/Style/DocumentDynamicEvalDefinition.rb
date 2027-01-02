#--- {"source": "a.class_eval \"b#{c}\"\na.class_eval \"b\"\neval(\"#{b}\") # c\na.class_eval(\"b#@c\")\n"}
#--- {"source": "a.class_eval <<~B, __FILE__, __LINE__ + 1\n  def #{c}(d) # def e(d)\n    #{f}      # g\n  end\nB\n"}
#--- {"source": "a.class_eval <<~B\n  # def x(d)\n  #   y\n  # end\n  def #{c}(d)\n    #{f}\n  end\nB\n"}
#--- {"source": "a.class_eval(\n  # def x(d)\n  #   y\n  # end\n  <<~B)\n  def #{c}(d)\n    #{f}\n  end\nB\n"}
#--- {"source": "a.class_eval(\n  # def x\n\n  # end\n  <<~B)\n  def #{c}\n  end\nB\n"}
#--- {"source": "a.class_eval <<~B\n  # other\n  def #{c}\n    \"\\#{d}\" # e\n  end\nB\n"}
#--- {"source": "a.class_eval <<~B\n  # def x\n  #   \"#{d}\"\n  # end\n  def #{c}\n    \"\\#{d}\"\n  end\nB\n"}
#--- {"source": "a.class_eval <<~B\n  #\n  #{c}\nB\n"}
#--- {"source": "a&.class_eval(\"#{b}\")\ninstance_eval \"#{b}\" do end\nmodule_eval `#{b}`\n"}
