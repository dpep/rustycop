#---
class A < ActionController::Base; end
class A < ::ActionController::Base; end
class A < ::ActionController::Base::B; end
class A < B::ActionController::Base; end
class B::ApplicationController < ActionController::Base; end
class ApplicationController < ActionController::Base; end
class ::ApplicationController < ActionController::Base; end
class ActionController::Base; end
class A
  ActionController::Base
end
class << ActionController::Base; end
A = Class.new(ActionController::Base)
A = ::Class.new(::ActionController::Base) { def a; end }
Class.new(ActionController::Base) { _1 }
Class.new ActionController::Base do end
Class&.new(ActionController::Base)
B::Class.new(ActionController::Base)
Class.new(A, ActionController::Base)
Class.new(ActionController::Base, a: 1)
Class.new(ActionController::Base, &a)
Class.new(*ActionController::Base)
#---
ApplicationController = Class.new(ActionController::Base)
::ApplicationController = Class.new(ActionController::Base)
A::ApplicationController = Class.new(ActionController::Base)
ApplicationController = Class.new(ActionController::Base) { a }
ApplicationController = Class.new(ActionController::Base) { _1 }
ApplicationController ||= Class.new(ActionController::Base)
ApplicationController = a(Class.new(ActionController::Base))
ApplicationController = Class.new(ActionController::Base).new
