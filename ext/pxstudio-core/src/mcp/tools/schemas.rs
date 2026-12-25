//! The `inputSchema` of the 17 PXTOOL-compatible tools, one function each.
//! Generated from `tests/fixtures/pxtool-tools.json` (PXTOOL `rpc_dispatcher.cpp`);
//! `tests/mcp_tools.rs` compares them with the fixture. Do not edit by hand:
//! a schema change is a compatibility change.
use serde_json::{Value, json};

pub fn get_devices() -> Value {
    json!({
        "properties": {
            "includeSimulationDevices": {
                "description": "Whether to include simulation/demo devices",
                "type": "boolean"
            }
        },
        "type": "object"
    })
}

pub fn start_capture() -> Value {
    json!({
        "properties": {
            "captureConfiguration": {
                "description": "Capture mode configuration",
                "properties": {
                    "captureRatio": {
                        "description": "Trigger position as percentage (0-100). 0=trigger at start, 100=trigger at end. Alternative to afterTriggerSeconds.",
                        "type": "integer"
                    },
                    "digitalCaptureMode": {
                        "description": "Digital trigger capture mode",
                        "properties": {
                            "afterTriggerSeconds": {
                                "description": "Post-trigger buffer duration in seconds",
                                "type": "number"
                            },
                            "linkedChannels": {
                                "description": "Additional channels with required state for trigger",
                                "items": {
                                    "properties": {
                                        "channelIndex": {
                                            "description": "Digital channel index",
                                            "type": "integer"
                                        },
                                        "state": {
                                            "description": "Required state: high or low",
                                            "enum": [
                                                "high",
                                                "low"
                                            ],
                                            "type": "string"
                                        }
                                    },
                                    "type": "object"
                                },
                                "type": "array"
                            },
                            "maxPulseWidthSeconds": {
                                "description": "Maximum pulse width for pulse trigger in seconds",
                                "type": "number"
                            },
                            "minPulseWidthSeconds": {
                                "description": "Minimum pulse width for pulse trigger in seconds",
                                "type": "number"
                            },
                            "triggerChannelIndex": {
                                "description": "Digital channel index for trigger (must be enabled)",
                                "type": "integer"
                            },
                            "triggerType": {
                                "description": "Trigger type: rising, falling, pulse_high, pulse_low",
                                "enum": [
                                    "rising",
                                    "falling",
                                    "pulse_high",
                                    "pulse_low"
                                ],
                                "type": "string"
                            }
                        },
                        "type": "object"
                    },
                    "manualCaptureMode": {
                        "properties": {
                            "sampleCount": {
                                "description": "Number of samples to capture",
                                "type": "integer"
                            }
                        },
                        "type": "object"
                    },
                    "repeatIntervalSeconds": {
                        "description": "Time between repeat captures in seconds. Only used with repeat capture mode. Default: 0.1",
                        "type": "number"
                    },
                    "timedCaptureMode": {
                        "properties": {
                            "durationSeconds": {
                                "description": "Capture duration in seconds",
                                "type": "number"
                            }
                        },
                        "type": "object"
                    }
                },
                "type": "object"
            },
            "deviceId": {
                "description": "Device ID to use for capture",
                "type": "string"
            },
            "logicDeviceConfiguration": {
                "description": "Logic device configuration",
                "properties": {
                    "analogChannels": {
                        "description": "Analog channel indices to enable",
                        "items": {
                            "type": "integer"
                        },
                        "type": "array"
                    },
                    "analogSampleRate": {
                        "description": "Analog sample rate in Hz",
                        "type": "integer"
                    },
                    "bufferOptions": {
                        "description": "Buffer configuration options. Device-specific.",
                        "type": "string"
                    },
                    "channelMode": {
                        "description": "Channel mode (e.g. Buffer, Stream). Device-specific.",
                        "type": "string"
                    },
                    "digitalChannels": {
                        "description": "Digital channel indices to enable",
                        "items": {
                            "type": "integer"
                        },
                        "type": "array"
                    },
                    "digitalFilter": {
                        "description": "Digital filter mode. Device-specific.",
                        "type": "string"
                    },
                    "digitalSampleRate": {
                        "description": "Digital sample rate in Hz",
                        "type": "integer"
                    },
                    "digitalThresholdVolts": {
                        "description": "Digital threshold voltage",
                        "type": "number"
                    },
                    "diskCacheEnabled": {
                        "description": "Enable disk cache for long captures",
                        "type": "boolean"
                    },
                    "diskCachePath": {
                        "description": "Custom disk cache directory path",
                        "type": "string"
                    },
                    "glitchFilters": {
                        "description": "Glitch filter configurations",
                        "items": {
                            "properties": {
                                "channelIndex": {
                                    "description": "Digital channel index to apply filter",
                                    "type": "integer"
                                },
                                "threshold": {
                                    "description": "Minimum pulse width in samples to filter out",
                                    "type": "number"
                                }
                            },
                            "type": "object"
                        },
                        "type": "array"
                    },
                    "operationMode": {
                        "description": "Device operation mode (e.g. Buffer, Stream, Internal test). Device-specific.",
                        "type": "string"
                    },
                    "rleEnabled": {
                        "description": "Enable RLE (Run-Length Encoding) compression",
                        "type": "boolean"
                    },
                    "streamBufferSizeGB": {
                        "description": "Disk stream buffer size in GB (1-1024). Used when diskCacheEnabled=true.",
                        "type": "number"
                    },
                    "streamMemBufferSizeGB": {
                        "description": "Memory stream buffer size in GB (1-64). Used when diskCacheEnabled=false.",
                        "type": "number"
                    },
                    "thresholdPreset": {
                        "description": "Threshold preset name (e.g. 1.8V, 3.3V, 5V, Adjustable). Some devices only support presets, not custom voltage.",
                        "type": "string"
                    }
                },
                "type": "object"
            }
        },
        "type": "object"
    })
}

pub fn stop_capture() -> Value {
    json!({
        "properties": {},
        "type": "object"
    })
}

pub fn wait_capture() -> Value {
    json!({
        "properties": {
            "timeoutSeconds": {
                "default": 300,
                "description": "Maximum time to wait in seconds",
                "type": "number"
            }
        },
        "type": "object"
    })
}

pub fn load_capture() -> Value {
    json!({
        "properties": {
            "filepath": {
                "description": "Path to the capture file to load",
                "type": "string"
            }
        },
        "required": [
            "filepath"
        ],
        "type": "object"
    })
}

pub fn save_capture() -> Value {
    json!({
        "properties": {
            "filepath": {
                "description": "Path to save the capture file",
                "type": "string"
            }
        },
        "required": [
            "filepath"
        ],
        "type": "object"
    })
}

pub fn close_capture() -> Value {
    json!({
        "properties": {},
        "type": "object"
    })
}

pub fn add_analyzer() -> Value {
    json!({
        "properties": {
            "analyzerLabel": {
                "description": "Custom label for the analyzer instance",
                "type": "string"
            },
            "analyzerName": {
                "description": "Name/ID of the analyzer to add (e.g. 'spi', 'i2c', 'uart')",
                "type": "string"
            },
            "settings": {
                "description": "Analyzer-specific settings (channel map, options, etc.)",
                "type": "object"
            },
            "stackOnAnalyzerId": {
                "description": "ID of an existing analyzer to stack this decoder on top of (for stacked/hierarchical decoding)",
                "type": "string"
            }
        },
        "required": [
            "analyzerName"
        ],
        "type": "object"
    })
}

pub fn remove_analyzer() -> Value {
    json!({
        "properties": {
            "analyzerId": {
                "description": "ID of the analyzer instance to remove",
                "type": "string"
            }
        },
        "required": [
            "analyzerId"
        ],
        "type": "object"
    })
}

pub fn list_analyzers() -> Value {
    json!({
        "properties": {},
        "type": "object"
    })
}

pub fn get_analyzer_options() -> Value {
    json!({
        "properties": {
            "analyzerName": {
                "description": "Name/ID of the analyzer (e.g. 'spi', 'i2c', 'uart')",
                "type": "string"
            }
        },
        "required": [
            "analyzerName"
        ],
        "type": "object"
    })
}

pub fn export_raw_data_csv() -> Value {
    json!({
        "properties": {
            "analogChannels": {
                "description": "Analog channel indices to export",
                "items": {
                    "type": "integer"
                },
                "type": "array"
            },
            "analogDownsampleRatio": {
                "default": 1,
                "description": "Downsample ratio for analog channels",
                "type": "integer"
            },
            "digitalChannels": {
                "description": "Digital channel indices to export",
                "items": {
                    "type": "integer"
                },
                "type": "array"
            },
            "directory": {
                "description": "Output directory for CSV files",
                "type": "string"
            },
            "iso8601Timestamp": {
                "default": false,
                "description": "Use ISO 8601 timestamp format",
                "type": "boolean"
            }
        },
        "required": [
            "directory"
        ],
        "type": "object"
    })
}

pub fn export_raw_data_binary() -> Value {
    json!({
        "properties": {
            "analogChannels": {
                "description": "Analog channel indices to export",
                "items": {
                    "type": "integer"
                },
                "type": "array"
            },
            "analogDownsampleRatio": {
                "default": 1,
                "description": "Downsample ratio for analog channels",
                "type": "integer"
            },
            "digitalChannels": {
                "description": "Digital channel indices to export",
                "items": {
                    "type": "integer"
                },
                "type": "array"
            },
            "directory": {
                "description": "Output directory for binary files",
                "type": "string"
            }
        },
        "required": [
            "directory"
        ],
        "type": "object"
    })
}

pub fn export_data_table_csv() -> Value {
    json!({
        "properties": {
            "analyzers": {
                "description": "Analyzers to export with their settings",
                "items": {
                    "properties": {
                        "analyzerId": {
                            "description": "Analyzer instance ID",
                            "type": "string"
                        },
                        "radixType": {
                            "description": "Radix type: 1=Binary, 2=Decimal, 3=Hex, 4=Ascii",
                            "type": "integer"
                        }
                    },
                    "type": "object"
                },
                "type": "array"
            },
            "filepath": {
                "description": "Output CSV file path",
                "type": "string"
            },
            "iso8601Timestamp": {
                "default": false,
                "description": "Use ISO 8601 timestamp format",
                "type": "boolean"
            }
        },
        "required": [
            "filepath"
        ],
        "type": "object"
    })
}

pub fn get_capture_status() -> Value {
    json!({
        "properties": {},
        "type": "object"
    })
}

pub fn get_channels() -> Value {
    json!({
        "properties": {},
        "type": "object"
    })
}

pub fn get_analyzer_results() -> Value {
    json!({
        "properties": {
            "analyzerId": {
                "description": "ID of the analyzer instance",
                "type": "string"
            },
            "endSample": {
                "description": "End sample for filtering results",
                "type": "integer"
            },
            "maxCount": {
                "default": 1000,
                "description": "Maximum number of annotations to return",
                "type": "integer"
            },
            "startSample": {
                "description": "Start sample for filtering results",
                "type": "integer"
            }
        },
        "required": [
            "analyzerId"
        ],
        "type": "object"
    })
}
