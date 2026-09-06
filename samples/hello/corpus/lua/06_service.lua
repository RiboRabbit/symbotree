-- Service.
local Greeter = {}
function Greeter.call(name)
  return "hello, " .. name
end
return Greeter
