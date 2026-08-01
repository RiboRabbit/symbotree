#ifndef SYMBOTREE_NESTED_IFDEF_HPP
#define SYMBOTREE_NESTED_IFDEF_HPP

#ifdef FEATURE_A
#ifdef FEATURE_B
inline int feature_value() { return 1; }
#else
inline int feature_value() { return 2; }
#endif
#else
inline int feature_value() { return 0; }
#endif

#endif
